#include "KKGameRoot.h"
#include "Misc/Paths.h"
#include "Misc/CommandLine.h"
#include "Misc/ConfigCacheIni.h"
#include "Misc/Parse.h"
#include "HAL/FileManager.h"
#include "Misc/FileHelper.h"
#include "Misc/ScopeLock.h"
#include "HAL/PlatformProperties.h"

namespace KKGameRootLocal
{
	constexpr const TCHAR* UserSection = TEXT("OKGameRoot");
	// DefaultGame.ini's values, taken before Get() first writes the user's choice over the config properties.
	FString ConfigRoot, ConfigLocalLibrary;
	bool bConfigTaken = false;
	void TakeConfig(UKKGameRoot* Game)
	{
		if (bConfigTaken) return;
		bConfigTaken = true;
		ConfigRoot = Game->Root;
		ConfigLocalLibrary = Game->LocalLibrary;
	}
	// The user's folders live in a file of their own, Saved/Config/<platform>/OKGameRoot.ini, NOT in
	// GameUserSettings.ini: a packaged start empties that whole file (UGameUserSettings::ValidateSettings deletes its
	// branch when the engine's own version entry is missing, which it always is here -- OKReaderUi.cpp has the
	// measurement). The game folder the reader found on the first start was gone on the second, and the cards said
	// 「沒有設定遊戲資料夾」 again (walkthrough 2026-12-18 C16, reproduced on the rehearsal package: a probe section
	// planted beside it went too). Read and written with FFileHelper, one "Key=Value" per line, as OKReaderUi does.
	FCriticalSection StoreLock;
	FString StorePath()
	{
		return FPaths::Combine(FPaths::GeneratedConfigDir(), ANSI_TO_TCHAR(FPlatformProperties::PlatformName()), TEXT("OKGameRoot.ini"));
	}
	TMap<FString, FString> ReadStore()
	{
		TMap<FString, FString> Out;
		FString Text;
		if (!FFileHelper::LoadFileToString(Text, *StorePath())) return Out;
		TArray<FString> Lines;
		Text.ParseIntoArrayLines(Lines);
		for (const FString& Line : Lines)
		{
			FString K, V;
			if (!Line.StartsWith(TEXT("[")) && Line.Split(TEXT("="), &K, &V)) Out.Add(K.TrimStartAndEnd(), V.TrimStartAndEnd());
		}
		return Out;
	}
	bool ReadUser(const TCHAR* Key, FString& Out)
	{
		{
			FScopeLock Scope(&StoreLock);
			const TMap<FString, FString> Store = ReadStore();
			if (const FString* Found = Store.Find(Key)) { Out = *Found; return true; }
			// Removed on purpose ("forget"): written as an empty line marker so the old copy below is not read back.
			if (Store.Contains(FString(Key) + TEXT(".cleared"))) return false;
		}
		// Up to 2026-12-18 the folder was kept in GameUserSettings.ini: honour what is still there (the editor keeps
		// its copy; a package's is emptied on start, so there it is usually gone already).
		return GConfig && GConfig->GetString(UserSection, Key, Out, GGameUserSettingsIni);
	}
	void WriteUser(const TCHAR* Key, const FString* Value)
	{
		FScopeLock Scope(&StoreLock);
		TMap<FString, FString> Store = ReadStore();
		Store.Remove(Key);
		Store.Remove(FString(Key) + TEXT(".cleared"));
		if (Value) Store.Add(Key, *Value);
		else Store.Add(FString(Key) + TEXT(".cleared"), TEXT("1"));
		FString Text = FString::Printf(TEXT("[%s]") LINE_TERMINATOR, UserSection);
		for (const TPair<FString, FString>& Each : Store) Text += Each.Key + TEXT("=") + Each.Value + LINE_TERMINATOR;
		IFileManager::Get().MakeDirectory(*FPaths::GetPath(StorePath()), true);
		FFileHelper::SaveStringToFile(Text, *StorePath(), FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
		// The old copy goes, so the two can never disagree.
		if (GConfig) { GConfig->RemoveKey(UserSection, Key, GGameUserSettingsIni); GConfig->Flush(false, GGameUserSettingsIni); }
	}
	void PublishLocalLibrary()
	{
		FPlatformMisc::SetEnvironmentVar(TEXT("OK_LOCAL_LIBRARY"), *UKKGameRoot::ResolvedLocalLibrary());
	}
}

UKKGameRoot::UKKGameRoot()
{
	// No built-in path. Everyone keeps the game somewhere else, so a path baked in here is one machine's and wrong for
	// every other one: it points the reader at a folder that is not there, and the cards then quietly open without
	// their zipmods (the user, 2026-11-24: 「我這是萬人遊戲，你怎麼能假設大家路徑一樣」). Empty until the user says
	// where it is (設定 › 遊戲目錄), or a card opened from inside an installation says so itself.
	Root.Empty();
}

// The folder as the disk spells it. The reader's own discovery answers from the mods index, which keeps its paths
// lower-cased (`d:/koikatusunshinezz`), and the settings page then showed a path nobody typed (walkthrough
// 2026-12-18 C16). Windows does not care about case, so this changes nothing but what is shown and kept.
static FString OnDiskSpelling(const FString& Path)
{
	if (Path.IsEmpty() || !FPaths::DirectoryExists(Path)) return Path;
	FString Disk = IFileManager::Get().GetFilenameOnDisk(*Path);
	if (Disk.IsEmpty() || (!Disk.Equals(Path, ESearchCase::IgnoreCase) && !FPaths::IsSamePath(Disk, Path))) return Path;
	Disk.ReplaceInline(TEXT("\\"), TEXT("/"));
	if (Disk.Len() >= 2 && Disk[1] == TEXT(':')) Disk[0] = FChar::ToUpper(Disk[0]);
	return Disk;
}

UKKGameRoot* UKKGameRoot::Get()
{
	using namespace KKGameRootLocal;
	UKKGameRoot* Game = GetMutableDefault<UKKGameRoot>();
	TakeConfig(Game);
	// -NoGameRoot: a package runs on its own base library and has no original game. The cooked Config still names
	// the build machine's game (DefaultGame.ini Root=D:/KoikatuSunshine), and the reader then listed and held open that
	// machine's UserData folders (2026-11-17, the Studio package). Tools/street_stage.lua packaged_launch passes it.
	// The user's own folder (SetUserRoot) is theirs and stands either way.
	FString User;
	Game->Root = ReadUser(TEXT("Root"), User) ? User : DefaultRoot();
	// A folder kept before the spelling was fixed (lower-cased by the discovery) is put right once per process.
	static bool bSpellingChecked = false;
	if (!bSpellingChecked && ReadUser(TEXT("Root"), User))
	{
		bSpellingChecked = true;
		const FString Disk = OnDiskSpelling(User);
		if (!Disk.Equals(User, ESearchCase::CaseSensitive)) { WriteUser(TEXT("Root"), &Disk); Game->Root = Disk; }
	}
	Game->LocalLibrary = ReadUser(TEXT("LocalLibrary"), User) ? User : ConfigLocalLibrary;
	// -GameRoot=<folder>: this process only, never written. A test run against a given installation used to have to
	// type it into 設定 › 遊戲目錄, which rewrites the one OKGameRoot.ini every editor -game run of this checkout shares
	// -- another session's chosen folder included (2026-12-21, the face-colour repro had to run on D: while the
	// checkout's setting named someone else's test folder). The same spelling the crowd conversion already passes.
	static const FString CommandLineRoot = [] { FString Root; FParse::Value(FCommandLine::Get(), TEXT("GameRoot="), Root); return Root.TrimStartAndEnd(); }();
	if (!CommandLineRoot.IsEmpty()) Game->Root = CommandLineRoot;
	return Game;
}

bool UKKGameRoot::NoGame()
{
	static const bool bNoGame = FParse::Param(FCommandLine::Get(), TEXT("NoGameRoot"));
	return bNoGame;
}

FString UKKGameRoot::DefaultRoot()
{
	KKGameRootLocal::TakeConfig(GetMutableDefault<UKKGameRoot>());
	return NoGame() ? FString() : KKGameRootLocal::ConfigRoot;
}

FString UKKGameRoot::DefaultLocalLibrary()
{
	KKGameRootLocal::TakeConfig(GetMutableDefault<UKKGameRoot>());
	return KKGameRootLocal::ConfigLocalLibrary;
}

void UKKGameRoot::SetUserRoot(const FString& Path)
{
	const FString Value = OnDiskSpelling(Path.TrimStartAndEnd());
	KKGameRootLocal::WriteUser(TEXT("Root"), &Value);
	Get();
}

void UKKGameRoot::SetUserLocalLibrary(const FString& Path)
{
	const FString Value = Path.TrimStartAndEnd();
	KKGameRootLocal::WriteUser(TEXT("LocalLibrary"), &Value);
	Get();
	KKGameRootLocal::PublishLocalLibrary();
}

void UKKGameRoot::ClearUserRoot()
{
	KKGameRootLocal::WriteUser(TEXT("Root"), nullptr);
	Get();
}

void UKKGameRoot::ClearUserLocalLibrary()
{
	KKGameRootLocal::WriteUser(TEXT("LocalLibrary"), nullptr);
	Get();
	KKGameRootLocal::PublishLocalLibrary();
}

FString UKKGameRoot::UserOrDefaultRoot()
{
	FString User;
	return KKGameRootLocal::ReadUser(TEXT("Root"), User) ? User : DefaultRoot();
}

bool UKKGameRoot::HasUserRoot()
{
	FString Unused;
	return KKGameRootLocal::ReadUser(TEXT("Root"), Unused);
}

bool UKKGameRoot::HasUserLocalLibrary()
{
	FString Unused;
	return KKGameRootLocal::ReadUser(TEXT("LocalLibrary"), Unused);
}

FString UKKGameRoot::ResolvedLocalLibrary()
{
	FString Library = Get()->LocalLibrary;
	if (Library.IsEmpty()) return Library;
	if (FPaths::IsRelative(Library)) Library = FPaths::ProjectDir() / Library;
	return FPaths::ConvertRelativePathToFull(Library);
}

FString UKKGameRoot::Abdata() const
{
	return FPaths::Combine(Root, TEXT("abdata"));
}

FString UKKGameRoot::Mods() const
{
	return FPaths::Combine(Root, TEXT("mods"));
}

FString UKKGameRoot::CharaFemale() const
{
	return FPaths::Combine(Root, TEXT("UserData"), TEXT("chara"), TEXT("female"));
}

FString UKKGameRoot::Coordinate() const
{
	return FPaths::Combine(Root, TEXT("UserData"), TEXT("coordinate"));
}

FKKGameRootChoice KKChooseGameRoot(const FString& Configured, const FString& CardsOwnInstall)
{
	auto HasMods=[](const FString& Folder){return !Folder.IsEmpty()&&FPaths::DirectoryExists(FPaths::Combine(Folder,TEXT("mods")));};
	FKKGameRootChoice Choice;
	Choice.Root=Configured;
	Choice.bConfiguredMissing=!Configured.IsEmpty()&&!HasMods(Configured);
	if(HasMods(CardsOwnInstall)&&!FPaths::IsSamePath(CardsOwnInstall,Configured))
	{
		Choice.Root=CardsOwnInstall;
		Choice.bFromCard=true;
	}
	return Choice;
}
