using System;
using System.IO;
using System.Net;
using System.Reflection;
using System.Runtime.Serialization;
using System.Runtime.Serialization.Json;
using System.Security.Cryptography;
using System.Text.RegularExpressions;

// Public GitHub Releases only. No account, machine or device information is sent.
internal sealed class Releases
{
    [DataContract]
    sealed class Release
    {
        [DataMember(IsRequired = true)] public string tag_name { get; set; }
        [DataMember(IsRequired = true)] public bool draft { get; set; }
        [DataMember(IsRequired = true)] public bool prerelease { get; set; }
        [DataMember(IsRequired = true)] public Asset[] assets { get; set; }
    }

    [DataContract]
    internal sealed class Asset
    {
        [DataMember] public string name { get; set; }
        [DataMember] public string state { get; set; }
        [DataMember] public string browser_download_url { get; set; }
        [DataMember] public string digest { get; set; }
        [DataMember] public int size { get; set; }
        internal Version Version;
    }

    readonly string product, repo;
    internal readonly Version Current;

    internal Releases(string product, Version version)
    {
        this.product = product;
        repo = "AVG33/" + product;
        Current = new Version(version.Major, version.Minor, version.Build);
    }

    internal Asset Latest()
    {
        return Parse(Fetch("https://api.github.com/repos/" + repo + "/releases/latest", 512 * 1024, false));
    }

    internal Asset Parse(byte[] data)
    {
        Release release;
        using (var stream = new MemoryStream(data))
            release = (Release)new DataContractJsonSerializer(typeof(Release)).ReadObject(stream);
        Version version;
        if (release == null || release.draft || release.prerelease ||
            !Regex.IsMatch(release.tag_name ?? "", @"\Av[0-9]{1,5}\.[0-9]{1,5}\.[0-9]{1,5}\z") ||
            !Version.TryParse(release.tag_name.Substring(1), out version))
            throw new InvalidDataException();
        if (version <= Current) return null;
        string name = product + ".exe";
        string url = "https://github.com/" + repo + "/releases/download/v" + version + "/" + name;
        foreach (var a in release.assets ?? new Asset[0])
        {
            if (a == null || a.name != name || a.state != "uploaded" || a.browser_download_url != url ||
                a.size < 1024 || a.size > 16 * 1024 * 1024 ||
                !Regex.IsMatch(a.digest ?? "", @"\Asha256:[0-9a-f]{64}\z")) continue;
            a.Version = version;
            return a;
        }
        throw new InvalidDataException();
    }

    internal byte[] Download(Asset asset)
    {
        byte[] bytes = Fetch(asset.browser_download_url, asset.size, true);
        Verify(asset, bytes);
        return bytes;
    }

    internal static void Verify(Asset asset, byte[] bytes)
    {
        using (var sha = SHA256.Create())
        {
            string hash = BitConverter.ToString(sha.ComputeHash(bytes)).Replace("-", "").ToLowerInvariant();
            if (bytes.Length != asset.size || asset.digest != "sha256:" + hash)
                throw new InvalidDataException();
        }
    }

    internal void CheckFile(Asset asset, string path)
    {
        Verify(asset, File.ReadAllBytes(path));
        var assembly = AssemblyName.GetAssemblyName(path);
        if (assembly.Name != product || assembly.Version.ToString(3) != asset.Version.ToString() ||
            asset.Version <= Current) throw new InvalidDataException();
    }

    internal static bool AllowedRedirect(Uri uri)
    {
        return uri.IsAbsoluteUri && uri.Scheme == "https" && uri.Port == 443 && uri.UserInfo == "" &&
            (uri.Host == "release-assets.githubusercontent.com" || uri.Host == "objects.githubusercontent.com");
    }

    byte[] Fetch(string url, int limit, bool download)
    {
        try { return Request(url, limit, download); }
        catch (WebException e)
        {
            if (e.Response != null)
            {
                e.Response.Dispose();
                throw;
            }
            if (e.Status == WebExceptionStatus.TrustFailure) throw;
            System.Threading.Thread.Sleep(1200);
            return Request(url, limit, download);
        }
    }

    byte[] Request(string url, int limit, bool download)
    {
        ServicePointManager.SecurityProtocol |= SecurityProtocolType.Tls12;
        var uri = new Uri(url);
        for (int hop = 0; hop <= 3; hop++)
        {
            var request = (HttpWebRequest)WebRequest.Create(uri);
            request.UserAgent = product + "/" + Current;
            request.AllowAutoRedirect = false;
            request.Timeout = request.ReadWriteTimeout = 15000;
            request.CachePolicy = new System.Net.Cache.RequestCachePolicy(System.Net.Cache.RequestCacheLevel.NoCacheNoStore);
            using (var response = (HttpWebResponse)request.GetResponse())
            {
                if (download && (int)response.StatusCode >= 300 && (int)response.StatusCode < 400)
                {
                    if (!Uri.TryCreate(response.Headers["Location"], UriKind.Absolute, out uri) ||
                        !AllowedRedirect(uri)) throw new InvalidDataException();
                    continue;
                }
                if (response.StatusCode != HttpStatusCode.OK || response.ContentLength > limit)
                    throw new InvalidDataException();
                using (var stream = response.GetResponseStream())
                using (var output = new MemoryStream())
                {
                    var buffer = new byte[16384];
                    int count;
                    while ((count = stream.Read(buffer, 0, buffer.Length)) > 0)
                    {
                        if (output.Length + count > limit) throw new InvalidDataException();
                        output.Write(buffer, 0, count);
                    }
                    return output.ToArray();
                }
            }
        }
        throw new InvalidDataException();
    }
}
