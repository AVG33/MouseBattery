using System;
class BatteryTests
{
    static int count = 0;
    static void Check(bool ok, string name)
    {
        if (!ok)
            throw new Exception(name);
        count++;
    }
    static Reading Vendor(int level, int state, bool prefix)
    {
        var data = new byte[] { 0xa1, 0, 2, 2, 0, 0x83, (byte)state, (byte)level };
        if (prefix)
        {
            var temp = new byte[65];
            Array.Copy(data, 0, temp, 1, 8);
            data = temp;
        }
        return Sensors.Decode83(data, "Mouse", "id", "USB");
    }
    static Reading Logi(int level, int state)
    {
        var data = new byte[] { 17, 1, 5, 0x1d, (byte)level, 0, (byte)state };
        return Sensors.DecodeLogi(data, "Mouse", "id", "USB");
    }
    static void Main()
    {
        foreach (bool prefix in new[] { true, false })
        {
            Check(Vendor(35, 0, prefix).Percent == 35, "percentage");
            Check(!Vendor(35, 0, prefix).Charging, "wireless");
            Check(Vendor(60, 1, prefix).Charging, "charging");
            Check(Vendor(100, 0, prefix).Status == "Полностью заряжена", "full");
            Check(Vendor(0, 0, prefix) == null, "no radio link");
            Check(Vendor(110, 1, prefix) == null, "invalid charge");
            Check(Vendor(25, 2, prefix) == null, "invalid flag");
        }
        Check(Sensors.Decode83(new byte[5], "", "", "") == null, "short report");
        Check(Sensors.Decode83(new byte[65], "", "", "") == null, "wrong opcode");
        Check(Sensors.Supports83("vid_373e&pid_001e"), "maya receiver");
        Check(Sensors.Supports83("vid_373e&pid_001c"), "maya usb");
        Check(!Sensors.Supports83("vid_37b0&pid_0002"), "bootloader");
        Check(!Sensors.Supports83("vid_1234&pid_001e"), "wrong vendor");
        Check(Logi(78, 1).Charging, "HID++ charge");
        Check(Logi(7, 0).Low, "HID++ low");
        Check(Logi(0, 3).Percent == 100, "HID++ full");
        Check(Logi(101, 0) == null, "HID++ invalid level");
        Check(Logi(0, 0) == null, "no exact level");
        Check(Logi(40, 6).Percent < 0, "temperature");
        Check(Reading.Level("Mouse", "", "Bluetooth", 58, null).Status.Contains("неизвестен"), "unknown charging");
        Check(Reading.Level("Mouse", "", "Bluetooth", 0, null).Percent == 0, "windows empty");
        Check(Reading.Level("Mouse", "", "USB", 105, null) == null, "invalid input");
        Check(Reading.Level(new String('x', 100), "", "Bluetooth", 98, null).Summary.Length <= 63, "tray limit");
        Console.WriteLine(count + " tests passed.");
    }
}
