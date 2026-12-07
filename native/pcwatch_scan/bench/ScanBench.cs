using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Threading;
using PCWatch.Core;

internal static class ScanBench
{
    private static void Main()
    {
        using (CancellationTokenSource cts = new CancellationTokenSource(TimeSpan.FromSeconds(240)))
        {
            Stopwatch sw = Stopwatch.StartNew();
            IList<CleanupCategory> cats = CleanupScanner.Scan(false, cts.Token, delegate(string s) { });
            sw.Stop();
            long total = 0;
            int files = 0;
            foreach (CleanupCategory c in cats)
            {
                if (c == null) continue;
                int cf = 0;
                foreach (CleanupItem i in c.Items) cf += i.FileCount;
                total += c.Size;
                files += cf;
                Console.WriteLine(string.Format("  {0,-28} {1,8:F1} MB  {2,8} files  ({3} items)", c.Title, c.Size / 1048576.0, cf, c.Items.Count));
            }
            Console.WriteLine(string.Format("TOTAL {0:F1} MB, {1} files, {2:F2} s", total / 1048576.0, files, sw.Elapsed.TotalSeconds));
        }
    }
}
