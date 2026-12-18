using System;
using System.IO;
using System.Collections.Generic;
using System.Linq;
using System.Windows.Forms;

class StudioTests
{
    static int checks;
    static void Check(bool success, string label)
    {
        if (!success)
            throw new Exception(label);
        checks++;
    }
    static void Reject(Action operation, string label)
    {
        try
        {
            operation();
        }
        catch (IOException) { checks++; return; }
        catch (InvalidDataException) { checks++; return; }
        throw new Exception(label);
    }
    // Fake HID responder. No Windows device handles are opened during these tests.
    class Model
    {
        internal int active = 1, writes = 0;
        internal bool reset, lose, fail;
        internal Dictionary<int, byte[]> bindings = new Dictionary<int, byte[]>();
        internal byte[] macro = new byte[0];
        internal Dictionary<int, byte[]> fields = new Dictionary<int, byte[]>{
            {0x100,new byte[]{1}}, {0x101,new byte[]{1,3,32,3,32}}, {0x102,new byte[]{1}}, {0x108,new byte[]{1}},
            {0x104,new byte[]{1}},{0x109,new byte[]{1}},{0x10b,new byte[]{0}},{0x113,new byte[]{0}},{0x114,new byte[]{0}},
            {0x201,new byte[18]}, {7,new byte[]{0,60}}, {8,new byte[]{0}}, {0x10d,new byte[]{0}}
        };
        public Model()
        {
            for (int i = 1; i <= 5; i++)
                bindings[i] = new byte[] { 1, 1, (byte)i };
            bindings[20] = new byte[] { 20, 1, 0 };
        }
        internal byte[] Reply(byte[] q)
        {
            if (q.Length != 65 || q[3] != 2 || q[4] > 58)
                throw new Exception("invalid frame");
            int op = q[6], g = q[5], key = g * 256 + (op & 127);
            var r = q.ToArray();
            r[1] = 0xa1;
            if (op < 128)
            {
                writes++;
                if (fail)
                    r[1] = 0xa2;
                if (lose || fail)
                    return r;
            }
            if (g == 0 && op == 133)
                r[7] = (byte)active;
            else if (g == 0 && op == 5)
                active = q[7];
            else if (g == 0 && op == 13)
                reset = true;
            else if (g == 3)
            {
                int button = q[8];
                if (op == 128)
                    bindings[button].CopyTo(r, 10);
                else if (op == 0)
                {
                    bindings[button] = q.Skip(10).Take(2 + q[11]).ToArray();
                    if (!bindings.Values.Any(b => b.SequenceEqual(new byte[] { 1, 1, 1 })))
                        throw new Exception("left click lost");
                }
                else
                    throw new Exception("button command");
            }
            else if (g == 4)
            {
                int pos = q[11] * 256 + q[12];
                if (op == 129)
                {
                    r[11] = (byte)(macro.Length >> 8);
                    r[12] = (byte)macro.Length;
                    if (macro.Length == 0)
                        r[1] = 162;
                }
                else if (op == 1)
                    macro = new byte[pos];
                else if (op == 2)
                    macro = new byte[0];
                else if (op == 3)
                    Array.Copy(q, 14, macro, pos, q[13]);
                else if (op == 131)
                    Array.Copy(macro, pos, r, 14, q[13]);
                else
                    throw new Exception("macro command");
            }
            else if (op >= 128)
            {
                fields[key].CopyTo(r, 8);
                r[4] = (byte)(fields[key].Length + 1);
            }
            else
                fields[key] = q.Skip(8).Take(key == 257 ? 1 + 4 * q[8] : q[4] - 1).ToArray();
            return r;
        }
    }
    [STAThread]
    static void Main()
    {
        var model = new Model();
        var dev = new Maya(model.Reply);
        var p = dev.Read();
        Check(p.Stage == 1 && p.X[0] == 800 && p.Y[0] == 800 && p.Sleep == 60, "default DPI");
        Check(p.Snap && p.Sync && !p.Fast && !p.Tracking, "sensor");
        dev.Save(p, p.Copy(), true);
        Check(model.writes == 0, "unchanged");
        var mod = p.Copy();
        mod.Buttons[0] = new byte[] { 1, 2 };
        Reject(() => dev.Save(p, mod, false), "no left click");
        Check(model.writes == 0, "validation before writes");
        mod.Buttons[1] = new byte[] { 1, 1 };
        mod.Count = 2;
        mod.Separate = true;
        mod.X[1] = 30000;
        mod.Y[1] = 100;
        mod.Stage = 2;
        mod.Colors[3] = 233;
        mod.Angle = -30;
        mod.Lift = 135;
        mod.Sleep = 1800;
        mod.Debounce = 15;
        mod.Fast = mod.Tracking = true;
        mod.Rate = 128;
        mod.Sync = mod.Snap = false;
        var actual = dev.Save(p, mod, false);
        Check(actual.EqualsConfig(mod), "all fields");
        Check(model.fields[0x114][0] == 226, "signed angle");
        Check(model.fields[7][0] == 7 && model.fields[7][1] == 8, "seconds");
        Check(model.fields[0x101][5] == 117 && model.fields[0x101][6] == 48, "DPI high byte");
        Check(model.bindings[2][2] == 1, "safe button swap");
        var simple = actual.Copy();
        simple.Stage = 1;
        simple.Count = 1;
        simple.Tracking = false;
        simple.Fast = false;
        Check(dev.Save(actual, simple, true).EqualsConfig(simple), "reduce count");
        var two = dev.Read(2);
        Check(two.Active == 1, "view profile");
        Check(dev.Save(two, two, true).Active == 2, "activate profile");
        Reject(() => dev.Save(two, two, false), "concurrent change");
        var invalid = two.Copy();
        invalid.Stage = 0;
        Reject(invalid.Validate, "invalid stage");
        invalid = two.Copy();
        invalid.Tracking = true;
        invalid.Fast = false;
        Reject(invalid.Validate, "fps without speed");
        invalid = two.Copy();
        invalid.X[0] = 30001;
        Reject(invalid.Validate, "too high");
        invalid = two.Copy();
        invalid.Angle = 31;
        Reject(invalid.Validate, "angle");
        dev.Reset(1);
        Check(model.reset, "reset");
        bool factory = false;
        new Maya(model.Reply, delegate
        {
            factory = true;
        }).FactoryReset();
        Check(factory, "factory dispatch");
        var sample = new byte[] { 9, 1, 2, 4, 32, 50, 3, 4, 10, 1, 1, 1, 33, 1, 12, 1, 0, 16, 255 };
        Check(Studio.Pack(Studio.ParseMacro(sample)).SequenceEqual(sample), "macro codec");
        Reject(() => Studio.ParseMacro(new byte[] { 33, 0 }), "incomplete delay");
        Reject(() => Studio.Pack(Studio.ParseMacro(new byte[] { 2, 4 })), "stuck input");
        Reject(() => Studio.Pack(Studio.ParseMacro(new byte[] { 1, 4 })), "stuck mouse");
        var blob = Enumerable.Range(0, 19).SelectMany(i => sample).ToArray();
        dev.StoreMacro(1, new byte[0], blob);
        Check(dev.Macro(1).SequenceEqual(blob), "macro multi-packet");
        Reject(() => dev.StoreMacro(1, new byte[0], sample), "concurrent macro");
        dev.StoreMacro(1, blob, new byte[0]);
        Check(dev.MacroSize(1) == 0, "erase macro");
        model.lose = true;
        var old = dev.Read();
        var changed = old.Copy();
        changed.Sleep = 10;
        Reject(() => dev.Save(old, changed, false), "failed readback");
        model.fail = true;
        Reject(() => dev.Save(old, changed, false), "device error");
        Console.WriteLine(checks + " studio tests passed.");
    }
}
