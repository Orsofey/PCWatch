using System;
using System.Collections.Generic;
using System.IO;

internal static class PathProbe
{
    private static int files;
    private static int longPath;
    private static int access;
    private static string longestError = "";

    private static void Walk(string dir)
    {
        string[] children;
        try { children = Directory.GetFiles(dir); }
        catch (PathTooLongException e) { longPath++; if (dir.Length > longestError.Length) longestError = dir; return; }
        catch (UnauthorizedAccessException) { access++; return; }
        catch (Exception) { access++; return; }
        files += children.Length;

        string[] dirs;
        try { dirs = Directory.GetDirectories(dir); }
        catch (PathTooLongException) { longPath++; return; }
        catch (Exception) { access++; return; }
        foreach (string child in dirs)
        {
            FileAttributes attrs;
            try { attrs = File.GetAttributes(child); }
            catch { continue; }
            if ((attrs & FileAttributes.ReparsePoint) != 0) continue;
            Walk(child);
        }
    }

    private static void Main(string[] args)
    {
        Walk(args[0]);
        Console.WriteLine("files=" + files + " pathTooLong=" + longPath + " otherErrors=" + access);
        Console.WriteLine("longest failing dir (" + longestError.Length + " chars): " + longestError);
    }
}
