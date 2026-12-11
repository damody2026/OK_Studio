#include "KKPreviewActor.h"
#include "Misc/AutomationTest.h"
#if WITH_DEV_AUTOMATION_TESTS
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FKKRigidFollowRouteTest,
	"OpenKoikatsu.Accessory.RigidFollowRoute",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FKKRigidFollowRouteTest::RunTest(const FString& Parameters)
{
	// **这道门断言的是那张决策表的行为，不是某一行源码在不在**
	// （2026-12-11 的教训：验源码文字的门，会在你修好的那天变红，而对 bug 一声都没响）。
	// **最关键的那一格**：共用骨架里没有、而 Rust 的私有 rig 答得出来 ⇒ 必须走 Session。
	// 把 `OKRigidFollowRoute` 的那一格改回 `Unavailable` ⇒ 这里就红。
	TestTrue(TEXT("私有 rig 答得出来的骨要走 Session"),
		OKRigidFollowRoute(false, true) == EOKRigidFollowRoute::Session);
	TestTrue(TEXT("共用骨架里有就走骨架"),
		OKRigidFollowRoute(true, true) == EOKRigidFollowRoute::Skeleton);
	TestTrue(TEXT("共用骨架优先，不被 Session 抢走"),
		OKRigidFollowRoute(true, false) == EOKRigidFollowRoute::Skeleton);
	TestTrue(TEXT("两边都答不出来才算 Unavailable"),
		OKRigidFollowRoute(false, false) == EOKRigidFollowRoute::Unavailable);
	return true;
}
#endif
