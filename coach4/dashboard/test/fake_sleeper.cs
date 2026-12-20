// Stand-in for a busy program (named fastchess.exe in the test): sleeps.
public static class FakeSleeper { public static int Main() { System.Threading.Thread.Sleep(180000); return 0; } }
