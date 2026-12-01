param(
    [string]$ExecutablePath = ''
)

$ErrorActionPreference = 'Stop'
$repositoryRoot = (Resolve-Path (Join-Path $PSScriptRoot '../../../../..')).Path
if ([string]::IsNullOrWhiteSpace($ExecutablePath)) {
    $ExecutablePath = Join-Path $repositoryRoot 'target/debug/burncloud-client.exe'
}
if (-not (Test-Path -LiteralPath $ExecutablePath -PathType Leaf)) {
    throw "找不到客户端程序：$ExecutablePath。请先运行 cargo build -p burncloud-client。"
}

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;

namespace BurnCloud.Tests {
    public static class ChatWindowDragHarness {
        [StructLayout(LayoutKind.Sequential)]
        private struct WindowRect {
            public int Left;
            public int Top;
            public int Right;
            public int Bottom;
        }

        [StructLayout(LayoutKind.Sequential)]
        private struct Point {
            public int X;
            public int Y;
        }

        [DllImport("user32.dll")]
        private static extern bool GetWindowRect(IntPtr window, out WindowRect rect);

        [DllImport("user32.dll")]
        private static extern bool GetCursorPos(out Point point);

        [DllImport("user32.dll")]
        private static extern uint GetWindowThreadProcessId(IntPtr window, out uint processId);

        [DllImport("user32.dll")]
        public static extern bool SetForegroundWindow(IntPtr window);

        [DllImport("user32.dll")]
        public static extern IntPtr GetForegroundWindow();

        [DllImport("user32.dll")]
        private static extern bool BringWindowToTop(IntPtr window);

        [DllImport("user32.dll")]
        private static extern IntPtr SetActiveWindow(IntPtr window);

        [DllImport("user32.dll")]
        private static extern IntPtr SetFocus(IntPtr window);

        [DllImport("kernel32.dll")]
        private static extern uint GetCurrentThreadId();

        [DllImport("user32.dll")]
        private static extern bool AttachThreadInput(uint currentThread, uint targetThread, bool attach);

        public static bool ActivateWindow(IntPtr window) {
            uint targetProcessId;
            uint targetThread = GetWindowThreadProcessId(window, out targetProcessId);
            IntPtr foreground = GetForegroundWindow();
            uint foregroundProcessId;
            uint foregroundThread = GetWindowThreadProcessId(foreground, out foregroundProcessId);
            uint currentThread = GetCurrentThreadId();
            bool attachedForeground = AttachThreadInput(currentThread, foregroundThread, true);
            bool attachedTarget = AttachThreadInput(currentThread, targetThread, true);
            try {
                ShowWindow(window, 5);
                BringWindowToTop(window);
                SetForegroundWindow(window);
                SetActiveWindow(window);
                SetFocus(window);
            }
            finally {
                if (attachedTarget) AttachThreadInput(currentThread, targetThread, false);
                if (attachedForeground) AttachThreadInput(currentThread, foregroundThread, false);
            }
            return GetForegroundWindow() == window;
        }

        [DllImport("user32.dll")]
        public static extern bool ShowWindow(IntPtr window, int command);

        [DllImport("user32.dll")]
        public static extern bool IsZoomed(IntPtr window);

        [DllImport("user32.dll")]
        public static extern uint GetDpiForWindow(IntPtr window);

        [DllImport("user32.dll")]
        public static extern bool SetCursorPos(int x, int y);

        [DllImport("user32.dll")]
        public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extraInfo);

        [DllImport("user32.dll")]
        private static extern short GetAsyncKeyState(int virtualKey);

        public static int[] ReadWindowRect(IntPtr window) {
            WindowRect rect;
            if (!GetWindowRect(window, out rect)) {
                throw new InvalidOperationException("无法读取客户端窗口矩形。");
            }
            return new int[] { rect.Left, rect.Top, rect.Right, rect.Bottom };
        }

        public static int[] ReadCursorPosition() {
            Point point;
            if (!GetCursorPos(out point)) {
                throw new InvalidOperationException("无法读取当前鼠标位置。");
            }
            return new int[] { point.X, point.Y };
        }
        public static bool IsPrimaryButtonDown() {
            return (GetAsyncKeyState(0x01) & 0x8000) != 0;
        }
    }
}
"@

function Wait-WindowState([IntPtr]$Window, [bool]$Maximized, [int]$TimeoutMilliseconds = 3000) {
    $deadline = [DateTime]::UtcNow.AddMilliseconds($TimeoutMilliseconds)
    do {
        if ([BurnCloud.Tests.ChatWindowDragHarness]::IsZoomed($Window) -eq $Maximized) {
            return
        }
        Start-Sleep -Milliseconds 50
    } while ([DateTime]::UtcNow -lt $deadline)
    throw "客户端窗口未能进入预期状态：最大化=$Maximized。"
}

function Invoke-HeaderDrag([IntPtr]$Window, [string]$StateName) {
    $shell = New-Object -ComObject WScript.Shell
    [void]$shell.AppActivate($process.Id)
    $activated = [BurnCloud.Tests.ChatWindowDragHarness]::ActivateWindow($Window)
    Start-Sleep -Milliseconds 250
    if (-not $activated -or [BurnCloud.Tests.ChatWindowDragHarness]::GetForegroundWindow() -ne $Window) {
        throw "客户端窗口不在前台：PID=$($process.Id)，HWND=$Window，foreground=$([BurnCloud.Tests.ChatWindowDragHarness]::GetForegroundWindow())。"
    }
    $before = [BurnCloud.Tests.ChatWindowDragHarness]::ReadWindowRect($Window)
    $scale = [BurnCloud.Tests.ChatWindowDragHarness]::GetDpiForWindow($Window) / 96.0
    $startX = $before[0] + [int][Math]::Round(180 * $scale)
    $startY = $before[1] + [int][Math]::Round(26 * $scale)
    $endX = $startX + [int][Math]::Round(120 * $scale)
    $endY = $startY + [int][Math]::Round(80 * $scale)

    # 在侧栏标题品牌和折叠按钮之间的空白处命中，避免误测其他控件。
    [void][BurnCloud.Tests.ChatWindowDragHarness]::SetCursorPos($startX, $startY)
    Start-Sleep -Milliseconds 100
    $cursor = [BurnCloud.Tests.ChatWindowDragHarness]::ReadCursorPosition()
    if ($cursor[0] -lt $before[0] -or $cursor[0] -ge $before[2] -or $cursor[1] -lt $before[1] -or $cursor[1] -ge $before[3]) {
        throw "$StateName 测试点不在目标客户端窗口矩形内：鼠标=($($cursor -join ','))，窗口=($($before -join ','))。"
    }
    [BurnCloud.Tests.ChatWindowDragHarness]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
    try {
        Start-Sleep -Milliseconds 80
        if (-not [BurnCloud.Tests.ChatWindowDragHarness]::IsPrimaryButtonDown()) {
            throw '系统未确认鼠标左键处于按下状态，不能继续判定拖窗结果。'
        }
        for ($step = 1; $step -le 10; $step++) {
            $x = $startX + [int](($endX - $startX) * $step / 10)
            $y = $startY + [int](($endY - $startY) * $step / 10)
            [void][BurnCloud.Tests.ChatWindowDragHarness]::SetCursorPos($x, $y)
            Start-Sleep -Milliseconds 45
        }
    }
    finally {
        [BurnCloud.Tests.ChatWindowDragHarness]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
    }
    Start-Sleep -Milliseconds 350

    $after = [BurnCloud.Tests.ChatWindowDragHarness]::ReadWindowRect($Window)
    $moved = ($before[0] -ne $after[0]) -or ($before[1] -ne $after[1]) -or ($before[2] -ne $after[2]) -or ($before[3] -ne $after[3])
    if (-not $moved) {
        throw "$StateName 状态下真实左键拖动后客户端窗口矩形未变化：($($before[0]),$($before[1]),$($before[2]),$($before[3])) -> ($($after[0]),$($after[1]),$($after[2]),$($after[3]))。"
    }

    Write-Output "PASS: $StateName 状态下 chat-sidebar-header 空白处命中客户端窗口，左键确实按下并拖动后窗口矩形变化。"
}

$process = Start-Process -FilePath $ExecutablePath -WorkingDirectory $repositoryRoot -PassThru
try {
    $deadline = (Get-Date).AddSeconds(45)
    $window = [IntPtr]::Zero
    while ([DateTime]::UtcNow -lt $deadline) {
        $process.Refresh()
        if ($process.HasExited) {
            throw "客户端在创建窗口前退出，退出码：$($process.ExitCode)"
        }
        if ($process.MainWindowHandle -ne [IntPtr]::Zero) {
            $window = $process.MainWindowHandle
            break
        }
        Start-Sleep -Milliseconds 250
    }
    if ($window -eq [IntPtr]::Zero) {
        throw '等待 45 秒仍未找到客户端主窗口。'
    }
    Start-Sleep -Seconds 4

    [void][BurnCloud.Tests.ChatWindowDragHarness]::ShowWindow($window, 3)
    Wait-WindowState -Window $window -Maximized $true
    Invoke-HeaderDrag -Window $window -StateName '最大化'

    [void][BurnCloud.Tests.ChatWindowDragHarness]::ShowWindow($window, 9)
    Wait-WindowState -Window $window -Maximized $false
    Invoke-HeaderDrag -Window $window -StateName '还原'
}
finally {
    if (-not $process.HasExited) {
        Stop-Process -Id $process.Id -Force
        Wait-Process -Id $process.Id -Timeout 10 -ErrorAction SilentlyContinue
    }
}
