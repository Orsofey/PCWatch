using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using PCWatch.Core;

internal static class CompareBench
{
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    private delegate int ScanCancellationCallback();

    [DllImport("pcwatch_scan.dll", CallingConvention = CallingConvention.Cdecl)]
    private static extern int scan_measure(byte[] path, UIntPtr len, long minAgeTicks, out ulong bytes, out ulong files, ScanCancellationCallback callback);

    [DllImport("pcwatch_scan.dll", CallingConvention = CallingConvention.Cdecl)]
    private static extern uint scan_abi_version();

    private static void MeasureRust(string path)
    {
        byte[] bytes = Encoding.UTF8.GetBytes(path);
        ulong size;
        ulong files;
        int rc = scan_measure(bytes, (UIntPtr)(uint)bytes.Length, 0, out size, out files, null);
        if (rc != 0) throw new InvalidOperationException("scan_measure rc=" + rc);
        Console.WriteLine(string.Format("  rust : files={0} size={1:F3} GB", files, size / 1073741824.0));
    }

    private static void Main(string[] args)
    {
        string path = args.Length > 0 ? args[0] : @"C:\OS\Ai_Agent";
        int runs = args.Length > 1 ? int.Parse(args[1]) : 3;
        Console.WriteLine("path: " + path);
        Console.WriteLine("abi: " + scan_abi_version());

        MeasureRust(path);

        for (int i = 0; i < runs; i++)
        {
            Stopwatch sw = Stopwatch.StartNew();
            long bytes;
            int files;
            FileOps.Measure(path, null, out bytes, out files, CancellationToken.None);
            sw.Stop();
            Console.WriteLine(string.Format("  cs   : run {0} files={1} size={2:F3} GB time={3:F3}s rate={4:F0} f/s", i + 1, files, bytes / 1073741824.0, sw.Elapsed.TotalSeconds, files / sw.Elapsed.TotalSeconds));
        }

        byte[] raw = Encoding.UTF8.GetBytes(path);
        for (int i = 0; i < runs; i++)
        {
            ulong size;
            ulong files;
            Stopwatch sw = Stopwatch.StartNew();
            int rc = scan_measure(raw, (UIntPtr)(uint)raw.Length, 0, out size, out files, null);
            sw.Stop();
            Console.WriteLine(string.Format("  rust : run {0} files={1} size={2:F3} GB time={3:F3}s rate={4:F0} f/s", i + 1, files, size / 1073741824.0, sw.Elapsed.TotalSeconds, files / sw.Elapsed.TotalSeconds));
        }
    }
}
