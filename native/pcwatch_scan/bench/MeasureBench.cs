using System;
using System.Diagnostics;
using System.Threading;
using System.IO;
using PCWatch.Core;

internal static class MeasureBench
{
    private static void Main(string[] args)
    {
        string path = args.Length > 0 ? args[0] : @"C:\OS\Ai_Agent";
        for (int run = 1; run <= 3; run++)
        {
            Stopwatch sw = Stopwatch.StartNew();
            long bytes;
            int files;
            FileOps.Measure(path, null, out bytes, out files, CancellationToken.None);
            sw.Stop();
            Console.WriteLine(string.Format("run {0}: files={1} size={2:F2} GB time={3:F3}s rate={4:F0} files/s", run, files, bytes / 1073741824.0, sw.Elapsed.TotalSeconds, files / sw.Elapsed.TotalSeconds));
        }
    }
}
