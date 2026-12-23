// OK_NO_ACTIVATE=1 (every game ok-game-mcp starts): it starts with its windows behind the others and leaves the operator the
// keyboard (2026-12-24: tests run while they work). Nothing to do with shading: it stands in this module because the engine
// makes the game's window before the project's own modules load, and this one loads earlier (PostConfigInit).
//
// Three things, until ten seconds after the engine runs or the operator clicks into the window; then it is one like any other:
// the window is shown without being activated, what would activate it later is refused, and should Windows put it in front all
// the same (refusing the activation does not keep it from that: the street stood there for 9 s, and the keys went nowhere),
// the window that was in front gets its place back.
#include "CoreMinimal.h"
#include "CoreGlobals.h"
#include "HAL/PlatformMisc.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"
#include <atomic>
#include <thread>
#if PLATFORM_WINDOWS
#include "Windows/AllowWindowsPlatformTypes.h"
#include <windows.h>
#include "Windows/HideWindowsPlatformTypes.h"

static std::atomic<bool> GOKLetForward{false};

static LRESULT CALLBACK OKNoActivateHook(int Code, WPARAM W, LPARAM L)
{
	if (Code == HCBT_ACTIVATE && !GOKLetForward)
	{
		if (!reinterpret_cast<const CBTACTIVATESTRUCT*>(L)->fMouse) return 1;
		GOKLetForward = true;
		UE_LOG(LogTemp, Display, TEXT("OK no-activate: clicked by the operator, let forward"));
	}
	if (Code == HCBT_CREATEWND && !GOKLetForward)
	{
		auto* New = reinterpret_cast<CBT_CREATEWND*>(L);
		if (New->lpcs && !(New->lpcs->style & WS_CHILD)) New->hwndInsertAfter = HWND_BOTTOM;
	}
	return ::CallNextHookEx(nullptr, Code, W, L);
}
static LRESULT CALLBACK OKShowBehindHook(int Code, WPARAM W, LPARAM L)
{
	const auto* Sent = reinterpret_cast<const CWPSTRUCT*>(L);
	if (Code == HC_ACTION && !GOKLetForward && Sent->message == WM_WINDOWPOSCHANGING && !(::GetWindowLongPtrW(Sent->hwnd, GWL_STYLE) & WS_CHILD))
	{
		auto* Place = reinterpret_cast<WINDOWPOS*>(Sent->lParam);
		Place->flags |= SWP_NOACTIVATE;
		if (!(Place->flags & SWP_NOZORDER) || (Place->flags & SWP_SHOWWINDOW)) { Place->hwndInsertAfter = HWND_BOTTOM; Place->flags &= ~SWP_NOZORDER; }
	}
	return ::CallNextHookEx(nullptr, Code, W, L);
}
static void OKGiveFrontBack()
{
	HWND Theirs = nullptr;
	int32 Given = 0;
	for (double Running = 0; !GOKLetForward && Running < 10.; ::Sleep(20))
	{
		if (GIsRunning) Running += 0.02;
		HWND Front = ::GetForegroundWindow();
		DWORD Process = 0;
		if (Front) ::GetWindowThreadProcessId(Front, &Process);
		if (Front && Process != ::GetCurrentProcessId()) Theirs = Front;
		else if (Front && Theirs && ::IsWindow(Theirs) && !GOKLetForward) { ::SetForegroundWindow(Theirs); ++Given; }
	}
	GOKLetForward = true;
	UE_LOG(LogTemp, Display, TEXT("OK no-activate: off again, the front given back %d times"), Given);
}
#endif

void OKInstallNoActivate()
{
#if PLATFORM_WINDOWS
	if (FPlatformMisc::GetEnvironmentVariable(TEXT("OK_NO_ACTIVATE")).IsEmpty() || FParse::Param(FCommandLine::Get(), TEXT("RenderOffScreen"))) return;
	const DWORD Thread = ::GetCurrentThreadId();
	const bool bOn = ::SetWindowsHookExW(WH_CBT, &OKNoActivateHook, nullptr, Thread) && ::SetWindowsHookExW(WH_CALLWNDPROC, &OKShowBehindHook, nullptr, Thread);
	std::thread(&OKGiveFrontBack).detach();
	UE_LOG(LogTemp, Display, TEXT("OK no-activate: %s"), bOn ? TEXT("on") : TEXT("could not be put on"));
#endif
}
