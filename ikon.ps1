# Lagger in en .ico-fil som ikon i en fardig exe. Anropas av bygg.ps1.
param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Ico)
$ErrorActionPreference = 'Stop'
Add-Type @"
using System; using System.IO; using System.Runtime.InteropServices;
public static class Ikon {
  [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern IntPtr BeginUpdateResource(string f, bool rensa);
  [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern bool UpdateResource(IntPtr h, IntPtr typ, IntPtr namn, ushort sprak, byte[] d, uint n);
  [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern bool EndUpdateResource(IntPtr h, bool kasta);
  static void Kolla(bool ok) { if (!ok) throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error()); }
  public static void Satt(string exe, string ico) {
    byte[] d = File.ReadAllBytes(ico);
    int n = BitConverter.ToUInt16(d, 4);
    var grupp = new MemoryStream(); var w = new BinaryWriter(grupp);
    w.Write((ushort)0); w.Write((ushort)1); w.Write((ushort)n);
    IntPtr h = BeginUpdateResource(exe, false);
    Kolla(h != IntPtr.Zero);
    for (int i = 0; i < n; i++) {
      int e = 6 + i * 16;
      int langd = BitConverter.ToInt32(d, e + 8), plats = BitConverter.ToInt32(d, e + 12);
      byte[] bild = new byte[langd]; Array.Copy(d, plats, bild, 0, langd);
      Kolla(UpdateResource(h, (IntPtr)3, (IntPtr)(i + 1), 0, bild, (uint)langd));
      w.Write(d, e, 12); w.Write((ushort)(i + 1));
    }
    byte[] g = grupp.ToArray();
    Kolla(UpdateResource(h, (IntPtr)14, (IntPtr)1, 0, g, (uint)g.Length));
    Kolla(EndUpdateResource(h, false));
  }
}
"@
[Ikon]::Satt($Exe, $Ico)
