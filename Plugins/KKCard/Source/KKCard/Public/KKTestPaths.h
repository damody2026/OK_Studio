#pragma once
#include "CoreMinimal.h"
#include "HAL/PlatformMisc.h"
#include "Misc/ConfigCacheIni.h"
#include "Misc/Paths.h"

// Where the tests find the original game on THIS machine. The specs used to name C:/portable/KoikatuSunshine, which has
// not existed here for a long time (AGENTS.md: the path in the docs is an example, the real one is local), so every test
// that wanted a card or the voice dump failed with a path error instead of saying it had nothing to run against.
//
// The order is the same one the game itself uses, so a machine set up for the reader is set up for the tests too:
//   1. OK_GAME_ROOT in the environment (what a test runner or a CI step would set),
//   2. the user's own choice, GameUserSettings.ini [OKGameRoot] Root (the reader's 設定 › 遊戲目錄 page),
//   3. Config/DefaultGame.ini [/Script/KKSideloader.KKGameRoot] Root.
// KKCard cannot link KKSideloader (it is the other way round), so this reads the two ini files as text rather than
// through UKKGameRoot. A test that needs the game asks for the root and skips itself when there is none.
namespace KKTest
{
	/// The game root as this machine has it, or empty when no source names one.
	inline FString GameRoot()
	{
		FString Root=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_GAME_ROOT"));
		auto FromIni=[](const FString& IniPath,const TCHAR* Section)
		{
			FString Value;
			if(FPaths::FileExists(IniPath))GConfig->GetString(Section,TEXT("Root"),Value,IniPath);
			return Value;
		};
		if(Root.IsEmpty())Root=FromIni(GGameUserSettingsIni,TEXT("OKGameRoot"));
		if(Root.IsEmpty())Root=FromIni(FPaths::ProjectConfigDir()/TEXT("DefaultGame.ini"),TEXT("/Script/KKSideloader.KKGameRoot"));
		Root=Root.TrimStartAndEnd().Replace(TEXT("\\"),TEXT("/"));
		while(Root.EndsWith(TEXT("/")))Root.LeftChopInline(1);
		return FPaths::DirectoryExists(Root)?Root:FString();
	}

	/// A folder of the game, "" when the game is not on this machine (so the caller skips instead of failing).
	inline FString GameDir(const FString& Relative)
	{
		const FString Root=GameRoot();
		return Root.IsEmpty()?FString():Root/Relative;
	}

	/// Her cards: <game>/UserData/chara/female.
	inline FString FemaleCards(){return GameDir(TEXT("UserData/chara/female"));}

	/// One card by name (no extension), "" without the game.
	inline FString FemaleCard(const FString& Name)
	{
		const FString Dir=FemaleCards();
		return Dir.IsEmpty()?FString():Dir/(Name+TEXT(".png"));
	}

	/// The voice dump the H voice tables are read from: OK_VOICE_ROOT, else <game>/voice_extract.
	inline FString VoiceRoot()
	{
		const FString Named=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_VOICE_ROOT"));
		if(!Named.IsEmpty()&&FPaths::DirectoryExists(Named))return Named;
		const FString Dumped=GameDir(TEXT("voice_extract"));
		return !Dumped.IsEmpty()&&FPaths::DirectoryExists(Dumped)?Dumped:FString();
	}

	/// Why a test is being skipped, for its log line: tests say this instead of failing on a path nobody has.
	inline const TCHAR* NoGameWhy(){return TEXT("no original game on this machine (set OK_GAME_ROOT, or the reader's game-directory setting): skipped");}
	inline const TCHAR* NoVoicesWhy(){return TEXT("no voice dump on this machine (set OK_VOICE_ROOT, or dump <game>/voice_extract): skipped");}
}

// A test that cannot run without the original game says so and passes, rather than failing on a path. UE has no
// first-class "skipped" result, so this is an info line in the report: the test's own checks are what can fail.
#define KKTEST_SKIP_WITHOUT_GAME() do{if(KKTest::GameRoot().IsEmpty()){AddInfo(KKTest::NoGameWhy());return true;}}while(0)
#define KKTEST_SKIP_WITHOUT_VOICES() do{if(KKTest::VoiceRoot().IsEmpty()){AddInfo(KKTest::NoVoicesWhy());return true;}}while(0)
