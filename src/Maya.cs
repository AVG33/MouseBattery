using System;
using System.IO;
using System.Linq;
using System.Collections.Generic;
using System.Threading;
using Microsoft.Win32.SafeHandles;

// Wire values for the Maya X profile-aware 64-byte vendor protocol.
// Keep the original payload for unknown bindings and untouched fields.
internal sealed class Profile
{
    internal int Number, Active;
    internal int[] X = new int[6], Y = new int[6];
    internal int Count, Stage;
    internal byte[] Colors;
    internal int Rate, Debounce, Lift, Sleep, Angle;
    internal bool Snap, Sync, Fast, Tracking, Separate;
    internal byte[][] Buttons = new byte[6][];
    internal static readonly int[] Ids = { 1, 2, 3, 4, 5, 20 };
    internal static readonly int[] Rates = { 2, 1, 32, 64, 128 };
    internal static readonly int[] Sleeps = { 10, 30, 60, 300, 600, 1800 };
    internal static readonly int[] Heights = { 135, 1, 2 };
    internal Profile Copy()
    {
        var v = (Profile)MemberwiseClone();
        v.X = (int[])X.Clone();
        v.Y = (int[])Y.Clone();
        v.Colors = (byte[])Colors.Clone();
        v.Buttons = Buttons.Select(a => a.ToArray()).ToArray();
        return v;
    }
    internal static bool Left(byte[] code)
    {
        return code.SequenceEqual(new byte[] { 1, 1 });
    }
    internal void Validate()
    {
        if (Number < 1 || Number > 3 || Active < 1 || Active > 3 || Count < 1 || Count > 6 || Stage < 1 || Stage > Count ||
           !Rates.Contains(Rate) || !Sleeps.Contains(Sleep) || !Heights.Contains(Lift) || Debounce < 0 || Debounce > 15 ||
           Angle < -30 || Angle > 30 || Colors.Length != 18 || Tracking && !Fast)
            throw new InvalidDataException("Параметры профиля выходят за пределы Maya X. Перечитайте профиль.");
        for (int i = 0; i < Count; i++)
            if (X[i] < 100 || X[i] > 30000 || Y[i] < 100 || Y[i] > 30000)
                throw new InvalidDataException("Допустимый DPI от 100 до 30 000.");
        if (!Buttons.Any(Left))
            throw new InvalidDataException("Оставьте хотя бы одну кнопку с левым щелчком.");
    }
    internal byte[] Dpi()
    {
        var list = new List<byte> { (byte)Count };
        for (int i = 0; i < Count; i++)
            list.AddRange(new[] { (byte)(X[i] >> 8), (byte)X[i], (byte)(Y[i] >> 8), (byte)Y[i] });
        return list.ToArray();
    }
    internal bool EqualsConfig(Profile b)
    {
        return Number == b.Number && Stage == b.Stage && Dpi().SequenceEqual(b.Dpi()) &&
            Colors.Take(Count * 3).SequenceEqual(b.Colors.Take(Count * 3)) && Rate == b.Rate &&
            Lift == b.Lift && Debounce == b.Debounce && Sleep == b.Sleep && Angle == b.Angle &&
            Fast == b.Fast && Tracking == b.Tracking && Sync == b.Sync && Snap == b.Snap && Separate == b.Separate &&
            Buttons.Select((v, i) => v.SequenceEqual(b.Buttons[i])).All(v => v);
    }
}
public static partial class Sensors
{
    internal static readonly object Channel = new object();
    internal static bool MayaPath(string path)
    {
        return path.Contains("&mi_02") && (path.Contains("vid_373e&pid_001e&") ||
              path.Contains("vid_373e&pid_001c&") || path.Contains("vid_373e&pid_001d&"));
    }
    internal static T WithMaya<T>(string key, Func<Maya, T> action)
    {
        lock (Channel)
        {
            Mouse m;
            if (Devices().TryGetValue(key, out m))
            {
                foreach (var path in m.paths.Where(MayaPath))
                {
                    using (var h = CreateFile(path, 0xc0000000, 3, IntPtr.Zero, 3, 0, IntPtr.Zero))
                    {
                        IntPtr d;
                        if (h.IsInvalid || !HidD_GetPreparsedData(h, out d))
                            continue;
                        var caps = new ushort[32];
                        try
                        {
                            if (HidP_GetCaps(d, caps) != 0x110000 || caps[1] != 65535 || caps[0] != 0 || caps[4] != 65)
                                continue;
                        }
                        finally { HidD_FreePreparsedData(d); }
                        var device = new Maya(delegate (byte[] report)
                        {
                            // A read can be retried if another mouse utility polled the device in between.
                            // Never automatically replay a write.
                            for (int pass = 0; pass < (report[6] >= 128 ? 3 : 1); pass++)
                            {
                                if (!HidD_SetFeature(h, report, 65))
                                    throw new IOException("Запрос отклонён устройством.");
                                for (int i = 0; i < 4; i++)
                                {
                                    Thread.Sleep(i == 0 ? 55 : 45);
                                    byte[] answer = new byte[65];
                                    if (HidD_GetFeature(h, answer, 65) && answer[3] == 2 && answer[5] == report[5] && answer[6] == report[6] &&
                                        (answer[1] == 161 || report[5] == 4 && report[6] == 129 && answer[1] == 162))
                                        return answer;
                                }
                            }
                            throw new IOException("Нет ответа. Разбудите мышь и закройте другие программы настройки.");
                        }, delegate
                        {
                            byte[] packet = new byte[65];
                            packet[3] = 2;
                            packet[4] = 2;
                            packet[7] = 192;
                            packet[8] = 1;
                            if (!HidD_SetFeature(h, packet, 65))
                                throw new IOException("Мышь не приняла запрос сброса.");
                            if (!path.Contains("pid_001c&"))
                            {
                                Thread.Sleep(1000);
                                packet[3] = 0;
                                packet[8] = 0;
                                if (!HidD_SetFeature(h, packet, 65))
                                    throw new IOException("Не удалось сбросить приёмник. Проверьте подключение.");
                            }
                            Thread.Sleep(900);
                        });
                        var battery = device.Exchange(0, 131, 2);
                        if (Decode83(battery, "", "", "") == null)
                            throw new IOException("Мышь не отвечает. Подвигайте её и повторите.");
                        return action(device);
                    }
                }
            }
            throw new IOException("Для настройки подключите LAMZU Maya X через USB или её приёмник.");
        }
    }
}

internal sealed class Maya
{
    readonly Func<byte[], byte[]> transport;
    readonly Action factory;
    internal Maya(Func<byte[], byte[]> io, Action factoryReset = null)
    {
        transport = io;
        factory = factoryReset;
    }
    internal void FactoryReset()
    {
        if (factory == null)
            throw new NotSupportedException();
        factory();
    }
    internal byte[] Exchange(int group, int opcode, int size, params byte[] payload)
    {
        if (size < 0 || size > 58 || payload.Length > size)
            throw new ArgumentException("Размер команды");
        var packet = new byte[65];
        packet[3] = 2;
        packet[4] = (byte)size;
        packet[5] = (byte)group;
        packet[6] = (byte)opcode;
        payload.CopyTo(packet, 7);
        var r = transport(packet);
        if (r == null || r.Length != 65 || r[3] != 2 || r[5] != group || r[6] != opcode || r[4] > 58)
            throw new IOException("Получен ответ на другую команду.");
        if (group == 4 && opcode == 129 && r[1] == 0xa2 && r[7] == 0 && r[8] == packet[8] && r.Skip(9).Take(4).All(x => x == 0))
            return r;
        if (r[1] != 0xa1)
            throw new IOException("Мышь отклонила команду " + group + "/" + opcode + ".");
        return r;
    }
    static int Word(byte[] b, int at)
    {
        return b[at] * 256 + b[at + 1];
    }
    int Active()
    {
        return Exchange(0, 133, 1)[7];
    }
    byte[] Param(int id, int group, int op, int size = 2, byte extra = 0)
    {
        var b = Exchange(group, op, size, (byte)id, extra);
        if (b[7] != id || b[4] < 2)
            throw new IOException("Не удалось подтвердить номер профиля.");
        return b;
    }
    internal Profile Read(int number = 0)
    {
        var p = new Profile();
        p.Active = Active();
        p.Number = number == 0 ? p.Active : number;
        int n = p.Number;
        if (n < 1 || n > 3)
            throw new IOException("Профиль недоступен.");
        var d = Param(n, 1, 129, 10, 6);
        p.Count = d[8];
        if (p.Count < 1 || p.Count > 6 || d[4] < p.Count * 4 + 2)
            throw new IOException("Не удалось прочитать DPI.");
        for (int i = 0; i < p.Count; i++)
        {
            p.X[i] = Word(d, 9 + i * 4);
            p.Y[i] = Word(d, 11 + i * 4);
        }
        p.Stage = Param(n, 1, 130)[8];
        p.Colors = Param(n, 2, 129, 19).Skip(8).Take(18).ToArray();
        p.Separate = Param(n, 1, 141)[8] == 1;
        p.Rate = Param(n, 1, 128)[8];
        if (p.Rate == 16)
            p.Rate = 1;
        p.Sleep = Word(Param(n, 0, 135, 3), 8);
        p.Debounce = Param(n, 0, 136)[8];
        p.Lift = Param(n, 1, 136)[8];
        p.Snap = Param(n, 1, 132)[8] == 1;
        p.Sync = Param(n, 1, 137)[8] == 1;
        p.Fast = Param(n, 1, 139)[8] == 1;
        p.Tracking = Param(n, 1, 147)[8] == 1;
        p.Angle = unchecked((sbyte)Param(n, 1, 148)[8]);
        for (int i = 0; i < 6; i++)
        {
            var b = Exchange(3, 128, 15, (byte)n, (byte)Profile.Ids[i], 0, 255, 10);
            if (b[7] != n || b[8] != Profile.Ids[i] || b[10] == 255 || b[11] > 10)
                throw new IOException("Не удалось прочитать назначение кнопки.");
            p.Buttons[i] = new byte[] { b[10] }.Concat(b.Skip(12).Take(b[11])).ToArray();
        }
        p.Validate();
        return p;
    }
    internal void Reset(int n)
    {
        if (n < 1 || n > 3)
            throw new ArgumentOutOfRangeException();
        Exchange(0, 13, 1, (byte)n);
        Thread.Sleep(400);
    }
    internal Profile Save(Profile old, Profile p, bool activate)
    {
        p.Validate();
        if (old.Number != p.Number)
            throw new InvalidDataException();
        var actual = Read(old.Number);
        if (!old.EqualsConfig(actual) || old.Active != actual.Active)
            throw new IOException("Профиль изменился. Нажмите «Перечитать».");
        if (old.EqualsConfig(p) && (!activate || old.Active == p.Number))
            return actual;
        byte id = (byte)p.Number;
        // Assign the new left click before changing the old one.
        foreach (int i in Enumerable.Range(0, 6).OrderByDescending(x => Profile.Left(p.Buttons[x])))
        {
            var action = p.Buttons[i];
            if (action.SequenceEqual(old.Buttons[i]))
                continue;
            var bytes = new byte[] { id, (byte)Profile.Ids[i], 0, action[0], (byte)(action.Length - 1) }.Concat(action.Skip(1)).ToArray();
            Exchange(3, 0, bytes.Length, bytes);
            var check = Exchange(3, 128, 15, id, (byte)Profile.Ids[i], 0, 255, 10);
            if (check[7] != id || check[8] != Profile.Ids[i] || check[10] != action[0] || check[11] != action.Length - 1 ||
                !check.Skip(12).Take(check[11]).SequenceEqual(action.Skip(1)))
                throw new IOException("Не подтверждено назначение кнопки.");
        }
        if (p.Separate != old.Separate)
            Exchange(1, 13, 2, id, (byte)(p.Separate ? 1 : 0));
        bool shrink = p.Count < old.Stage;
        if (shrink)
            Exchange(1, 2, 2, id, (byte)p.Stage);
        if (!old.Dpi().SequenceEqual(p.Dpi()))
            Exchange(1, 1, 26, new[] { id }.Concat(p.Dpi()).ToArray());
        if (!shrink && p.Stage != old.Stage)
            Exchange(1, 2, 2, id, (byte)p.Stage);
        if (!p.Colors.SequenceEqual(old.Colors))
            Exchange(2, 1, 19, new[] { id }.Concat(p.Colors).ToArray());
        if (p.Sleep != old.Sleep)
            Exchange(0, 7, 3, id, (byte)(p.Sleep >> 8), (byte)p.Sleep);
        if (p.Debounce != old.Debounce)
            Exchange(0, 8, 2, id, (byte)p.Debounce);
        if (p.Lift != old.Lift)
            Exchange(1, 8, 2, id, (byte)p.Lift);
        if (p.Sync != old.Sync)
            Exchange(1, 9, 2, id, (byte)(p.Sync ? 1 : 0));
        if (p.Snap != old.Snap)
            Exchange(1, 4, 2, id, (byte)(p.Snap ? 1 : 0));
        if (p.Angle != old.Angle)
            Exchange(1, 20, 2, id, unchecked((byte)p.Angle));
        if (old.Tracking && !p.Tracking)
            Exchange(1, 19, 2, id, 0);
        if (p.Fast != old.Fast)
            Exchange(1, 11, 2, id, (byte)(p.Fast ? 1 : 0));
        if (!old.Tracking && p.Tracking)
            Exchange(1, 19, 2, id, 1);
        if (p.Rate != old.Rate)
            Exchange(1, 0, 2, id, (byte)p.Rate);
        if (activate && old.Active != id)
        {
            Exchange(0, 5, 1, id);
            Thread.Sleep(300);
        }
        var result = Read(id);
        if (!p.EqualsConfig(result) || activate && result.Active != id)
            throw new IOException("Часть настроек не подтверждена. Перечитайте профиль.");
        return result;
    }
    internal int MacroSize(int slot)
    {
        if (slot < 1 || slot > 30)
            throw new ArgumentOutOfRangeException();
        var r = Exchange(4, 129, 6, 0, (byte)slot);
        if (Word(r, 7) != slot || Word(r, 9) != 0)
            throw new IOException("Не удалось прочитать слот.");
        return Word(r, 11);
    }
    internal byte[] Macro(int slot)
    {
        int length = MacroSize(slot);
        if (length > 4096)
            throw new IOException("Этот макрос слишком велик для редактора.");
        var result = new byte[length];
        for (int at = 0; at < length; at += 50)
        {
            int count = Math.Min(50, length - at);
            var r = Exchange(4, 131, 7 + count, 0, (byte)slot, 0, 0, (byte)(at >> 8), (byte)at, (byte)count);
            if (Word(r, 7) != slot || Word(r, 11) != at || r[13] != count)
                throw new IOException("Не удалось прочитать макрос.");
            Array.Copy(r, 14, result, at, count);
        }
        return result;
    }
    internal void StoreMacro(int slot, byte[] before, byte[] data)
    {
        if (data.Length > 4096)
            throw new IOException("Макрос слишком длинный.");
        if (!Macro(slot).SequenceEqual(before))
            throw new IOException("Слот изменился. Загрузите его ещё раз.");
        if (data.SequenceEqual(before))
            return;
        if (data.Length == 0)
            Exchange(4, 2, 2, 0, (byte)slot);
        else
        {
            Exchange(4, 1, 6, 0, (byte)slot, 0, 0, (byte)(data.Length >> 8), (byte)data.Length);
            for (int at = 0; at < data.Length; at += 51)
            {
                int count = Math.Min(51, data.Length - at);
                var b = new byte[] { 0, (byte)slot, 0, 0, (byte)(at >> 8), (byte)at, (byte)count }.Concat(data.Skip(at).Take(count)).ToArray();
                Exchange(4, 3, b.Length, b);
            }
        }
        if (!Macro(slot).SequenceEqual(data))
            throw new IOException("Мышь не подтвердила содержимое слота.");
    }
}
