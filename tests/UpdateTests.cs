using System;
using System.IO;
using System.Text;
using System.Security.Cryptography;

class UpdateTests
{
    static int checks;
    static void Check(bool success)
    {
        if (!success) throw new Exception("Update check " + (checks + 1));
        checks++;
    }

    static void Reject(Action action)
    {
        try { action(); }
        catch (InvalidDataException) { Check(true); return; }
        throw new Exception("Invalid release accepted");
    }

    static void Main()
    {
        var feed = new Releases("Example", new Version(1, 4, 0, 0));
        var data = new byte[2048];
        string hash;
        using (var sha = SHA256.Create())
            hash = BitConverter.ToString(sha.ComputeHash(data)).Replace("-", "").ToLowerInvariant();
        string json = @"{'tag_name':'v1.10.0','draft':false,'prerelease':false,'assets':[
            {'name':'Example.exe','size':2048,'state':'uploaded','digest':'sha256:HASH',
            'browser_download_url':'https://github.com/AVG33/Example/releases/download/v1.10.0/Example.exe'}]}"
            .Replace('\'', '"').Replace("HASH", hash);
        Func<string, Releases.Asset> parse = s => feed.Parse(Encoding.UTF8.GetBytes(s));
        var asset = parse(json);
        Check(asset.Version == new Version(1, 10, 0));
        Check(parse(json.Replace("1.10.0", "1.4.0")) == null);
        Check(parse(json.Replace("1.10.0", "1.3.9")) == null);
        Reject(() => parse(json.Replace("1.10.0", "1.5.0-rc")));
        Reject(() => parse(json.Replace("draft\":false", "draft\":true")));
        Reject(() => parse(json.Replace("prerelease\":false", "prerelease\":true")));
        Reject(() => parse(json.Replace("uploaded", "open")));
        Reject(() => parse(json.Replace("AVG33", "other")));
        Reject(() => parse(json.Replace("Example.exe", "Wrong.exe")));
        Reject(() => parse(json.Replace("2048", "17000000")));
        Reject(() => parse(json.Replace("sha256:", "")));
        Reject(() => parse(json.Replace("https://", "http://")));
        Check(Releases.AllowedRedirect(new Uri("https://release-assets.githubusercontent.com/file")));
        Check(!Releases.AllowedRedirect(new Uri("http://release-assets.githubusercontent.com/file")));
        Check(!Releases.AllowedRedirect(new Uri("https://release-assets.githubusercontent.com.example.org/file")));
        Check(!Releases.AllowedRedirect(new Uri("https://objects.githubusercontent.com:8443/file")));
        Releases.Verify(asset, data);
        Check(true);
        Reject(() => Releases.Verify(asset, new byte[2047]));
        data[0]++;
        Reject(() => Releases.Verify(asset, data));
        Console.WriteLine(checks + " update tests passed.");
    }
}
