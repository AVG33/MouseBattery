using System;
using Microsoft.Win32.SafeHandles;
using System.Runtime.InteropServices;
public static partial class Sensors
{
    // Characteristic layout from bthledef.h (BTH_LE_UUID contains a 4-byte aligned union).
    [StructLayout(LayoutKind.Explicit, Size = 36)]
    struct Characteristic
    {
        [FieldOffset(0)] public ushort serviceHandle;
        [FieldOffset(4)] public byte shortId;
        [FieldOffset(8)] public Guid uuid;
        [FieldOffset(8)] public ushort id;
        [FieldOffset(24)] public ushort handle;
        [FieldOffset(26)] public ushort valueHandle;
        [FieldOffset(28)] public byte broadcast;
        [FieldOffset(29)] public byte readable;
        [FieldOffset(30)] public ushort flags;
        [FieldOffset(32)] public uint moreFlags;
    }
    [DllImport("BluetoothApis.dll")]
    static extern int BluetoothGATTGetCharacteristics(SafeFileHandle h, IntPtr service, ushort count, [Out] Characteristic[] items, out ushort actual, uint flags);
    [DllImport("BluetoothApis.dll")]
    static extern int BluetoothGATTGetCharacteristicValue(SafeFileHandle h, ref Characteristic item, uint size, [Out] byte[] value, out ushort actual, uint flags);
    static Reading BluetoothLevel(Mouse m)
    {
        Guid battery = new Guid("0000180f-0000-1000-8000-00805f9b34fb");
        Guid level = new Guid("00002a19-0000-1000-8000-00805f9b34fb");
        foreach (var path in Paths(battery))
        {
            int end = path.LastIndexOf("#{", StringComparison.Ordinal);
            if (end <= 4)
                continue;
            var id = path.Substring(4, end - 4).Replace('#', '\\').ToUpperInvariant();
            uint node;
            if (Container(id, out node) != m.id)
                continue;
            using (var h = CreateFile(path, 0x80000000, 3, IntPtr.Zero, 3, 0, IntPtr.Zero))
            {
                if (h.IsInvalid)
                    continue;
                ushort count;
                var items = new Characteristic[32];
                if (BluetoothGATTGetCharacteristics(h, IntPtr.Zero, 32, items, out count, 0) != 0)
                    continue;
                for (int i = 0; i < Math.Min(items.Length, (int)count); i++)
                {
                    var ch = items[i];
                    if (ch.readable == 0 || !(ch.shortId != 0 ? ch.id == 0x2a19 : ch.uuid == level))
                        continue;
                    byte[] data = new byte[16];
                    ushort length;
                    if (BluetoothGATTGetCharacteristicValue(h, ref ch, (uint)data.Length, data, out length, 0) == 0 &&
                       length >= 5 && BitConverter.ToUInt32(data, 0) == 1 && data[4] <= 100)
                        return Reading.Level(m.name, m.id, "Bluetooth", data[4], null);
                }
            }
        }
        return null;
    }
}
