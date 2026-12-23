// OK_NO_ACTIVATE=1 (every game ok-game-mcp starts): its windows open behind the others and leave the operator the keyboard
// (2026-12-24: tests run while they work). Nothing to do with shading: it stands in this module because the engine makes the
// game's window before the project's own modules load, and this one loads earlier (PostConfigInit).
#include "CoreMinimal.h"
#include "HAL/PlatformMisc.h"
#if PLATFORM_WINDOWS
#include "Windows/AllowWindowsPlatformTypes.h"
#include <windows.h>
#include "Windows/HideWindowsPlatformTypes.h"

static LRESULT CALLBACK OKNoActivateHook(int Code, WPARAM W, LPARAM L)
{
	// Until the operator has clicked into one: from then on it is a window like any other (Alt+Tab too).
	static bool bTheirs = false;
	if (Code == HCBT_ACTIVATE && !bTheirs)
	{
		bTheirs = reinterpret_cast<const CBTACTIVATESTRUCT*>(L)->fMouse != 0;
		UE_LOG(LogTemp, Display, TEXT("OK no-activate: %s"), bTheirs ? TEXT("clicked by the operator, let forward") : TEXT("kept back"));
		if (!bTheirs) return 1;
	}
	if (Code == HCBT_CREATEWND)
	{
		auto* New = reinterpret_cast<CBT_CREATEWND*>(L);
		if (New->lpcs && !(New->lpcs->style & WS_CHILD)) New->hwndInsertAfter = HWND_BOTTOM;
	}
	return ::CallNextHookEx(nullptr, Code, W, L);
}
#endif

void OKInstallNoActivate()
{
#if PLATFORM_WINDOWS
	if (FPlatformMisc::GetEnvironmentVariable(TEXT("OK_NO_ACTIVATE")).IsEmpty()) return;
	const HHOOK Hook = ::SetWindowsHookExW(WH_CBT, &OKNoActivateHook, nullptr, ::GetCurrentThreadId());
	UE_LOG(LogTemp, Display, TEXT("OK no-activate: %s"), Hook ? TEXT("on") : TEXT("could not be put on"));
#endif
}
