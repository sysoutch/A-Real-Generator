# Fills in the app's Windows dialogs with window messages, so it needs neither the mouse nor the
# keyboard of whoever is using the computer.
param([Parameter(Mandatory)][int]$ProcessId, [Parameter(Mandatory)][string]$File, [ValidateSet('save', 'open', 'folder')][string]$Kind = 'save')
$ErrorActionPreference = 'Stop'
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class Dialog {
    delegate bool Each(IntPtr window, IntPtr more);
    [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr more);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent, Each each, IntPtr more);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out int process);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern int GetDlgCtrlID(IntPtr window);
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr window, uint which);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder name, int size);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr window, uint message, IntPtr a, StringBuilder text);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr window, uint message, IntPtr a, string text);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr window, uint message, IntPtr a, IntPtr b);

    static string ClassOf(IntPtr window) { var name = new StringBuilder(99); GetClassName(window, name, 99); return name.ToString(); }
    public static IntPtr Find(int process) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((w, _) => { int p; GetWindowThreadProcessId(w, out p);
            if (p == process && IsWindowVisible(w) && ClassOf(w) == "#32770") found = w; return found == IntPtr.Zero; }, IntPtr.Zero);
        return found;
    }
    public static IntPtr Control(IntPtr dialog, string kind, int id) {
        IntPtr found = IntPtr.Zero;
        EnumChildWindows(dialog, (w, _) => { if (GetDlgCtrlID(w) == id && ClassOf(w) == kind) found = w; return found == IntPtr.Zero; }, IntPtr.Zero);
        return found;
    }
    public static bool HasOwner(IntPtr window) { return GetWindow(window, 4) != IntPtr.Zero; }
    public static string Read(IntPtr field) { var text = new StringBuilder(999); SendMessage(field, 0x0D, (IntPtr)999, text); return text.ToString(); }
    public static void Write(IntPtr field, string text) { SendMessage(field, 0x0C, IntPtr.Zero, text); }
    public static void Click(IntPtr button) { PostMessage(button, 0xF5, IntPtr.Zero, IntPtr.Zero); }
}
"@
$NameField = @{ save = 1001; open = 1148; folder = 1152 }[$Kind]
$OkButton = 1

$deadline = (Get-Date).AddSeconds(15)
do {
    Start-Sleep -Milliseconds 300
    if ((Get-Date) -gt $deadline) { throw "the $Kind dialog did not open" }
    $dialog = [Dialog]::Find($ProcessId)
    $field = [Dialog]::Control($dialog, 'Edit', $NameField)
} until ($field -ne [IntPtr]::Zero -and ($Kind -ne 'save' -or [Dialog]::Read($field)))
"suggested name: $([Dialog]::Read($field)); belongs to the window: $([Dialog]::HasOwner($dialog))"
[Dialog]::Write($field, $File)
[Dialog]::Click([Dialog]::Control($dialog, 'Button', $OkButton))
