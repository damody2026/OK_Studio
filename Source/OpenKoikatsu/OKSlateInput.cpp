#include "OKSlateInput.h"
#include "Containers/Ticker.h"
#include "Dom/JsonObject.h"
#include "Dom/JsonValue.h"
#include "Engine/Engine.h"
#include "Engine/GameViewportClient.h"
#include "Framework/Application/SlateApplication.h"
#include "Framework/Application/IInputProcessor.h"
#include "Framework/Application/SlateUser.h"
#include "GenericPlatform/ICursor.h"
// winnls.h defines these as macros; in a unity file after a source that included the Windows headers they replaced
// DreamGUI's constants of the same names (DreamUITextData.h: C2059). Hidden for its headers only.
#pragma push_macro("HIGH_SURROGATE_START")
#pragma push_macro("HIGH_SURROGATE_END")
#pragma push_macro("LOW_SURROGATE_START")
#pragma push_macro("LOW_SURROGATE_END")
#undef HIGH_SURROGATE_START
#undef HIGH_SURROGATE_END
#undef LOW_SURROGATE_START
#undef LOW_SURROGATE_END
#include "Interaction/UITextInput.h"
#pragma pop_macro("LOW_SURROGATE_END")
#pragma pop_macro("LOW_SURROGATE_START")
#pragma pop_macro("HIGH_SURROGATE_END")
#pragma pop_macro("HIGH_SURROGATE_START")
#include "Core/Components/DreamWidget.h"
#include "UnrealClient.h"
#include "UObject/UObjectIterator.h"
#include "Widgets/SViewport.h"

namespace
{
FModifierKeysState StateOf(const OKSlateInput::FModifiers& M)
{
	return FModifierKeysState(M.bShift,false,M.bCtrl,false,M.bAlt,false,M.bCmd,false,false);
}
// The modifier keys that are down, in the order a hand presses them.
TArray<FKey> ModifierKeys(const OKSlateInput::FModifiers& M)
{
	TArray<FKey> Out;
	if(M.bCtrl)Out.Add(EKeys::LeftControl);
	if(M.bAlt)Out.Add(EKeys::LeftAlt);
	if(M.bShift)Out.Add(EKeys::LeftShift);
	if(M.bCmd)Out.Add(EKeys::LeftCommand);
	return Out;
}
bool SendKey(const FKey& Key,const FModifierKeysState& State,bool bDown)
{
	if(!FSlateApplication::IsInitialized()||!Key.IsValid())return false;
	const uint32* KeyCode=nullptr;const uint32* CharCode=nullptr;
	FInputKeyManager::Get().GetCodesFromKey(Key,KeyCode,CharCode);
	const FKeyEvent Event(Key,State,FSlateApplication::Get().GetUserIndexForKeyboard(),false,CharCode?*CharCode:0,KeyCode?*KeyCode:0);
	return bDown?FSlateApplication::Get().ProcessKeyDownEvent(Event):FSlateApplication::Get().ProcessKeyUpEvent(Event);
}
void SendChar(TCHAR C,const FModifierKeysState& State)
{
	if(FSlateApplication::IsInitialized())FSlateApplication::Get().ProcessKeyCharEvent(FCharacterEvent(C,State,FSlateApplication::Get().GetUserIndexForKeyboard(),false));
}
// The character a key types on its own (the platform sends it after the key down).
TCHAR CharOfKey(const FKey& Key)
{
	if(Key==EKeys::Enter)return TEXT('\r');
	if(Key==EKeys::Tab)return TEXT('\t');
	if(Key==EKeys::BackSpace)return TEXT('\b');
	return 0;
}
// The key a character is typed with, when the keyboard has one.
FKey KeyOfChar(TCHAR C)
{
	if(C==TEXT(' '))return EKeys::SpaceBar;
	if(C==TEXT('\r')||C==TEXT('\n'))return EKeys::Enter;
	if(C==TEXT('\t'))return EKeys::Tab;
	if(C>=128)return EKeys::Invalid;
	const uint32 Upper=uint32(FChar::ToUpper(C));
	const bool bAlnum=FChar::IsAlnum(C);
	return FInputKeyManager::Get().GetKeyFromCodes(bAlnum?Upper:0,Upper);
}

bool ToAbsolute(const FVector2D& Pixel,FVector2D& Out)
{
	if(!GEngine||!GEngine->GameViewport||!GEngine->GameViewport->Viewport)return false;
	TSharedPtr<SViewport> Widget=GEngine->GameViewport->GetGameViewportWidget();
	const FIntPoint Size=GEngine->GameViewport->Viewport->GetSizeXY();
	if(!Widget.IsValid()||Size.X<=0||Size.Y<=0)return false;
	const FGeometry& G=Widget->GetCachedGeometry();
	const FVector2D Position(G.GetAbsolutePosition()),Extent(G.GetAbsoluteSize());
	Out=Position+Pixel*Extent/FVector2D(Size);
	return true;
}
// Mouse buttons this input holds down (a real mouse's would be in the platform's state; ours only in the events).
TSet<FKey> GPressed;
FVector2D GLastAbsolute=FVector2D::ZeroVector;

// The cursor of this game alone. The operator's own mouse is never moved, shown, hidden or fenced in by a control channel
// (2026-12-24: "stop moving my mouse"); Slate asks its user's cursor for all of that, so ours stands there meanwhile.
class FGameCursor:public ICursor
{
public:
	virtual FVector2D GetPosition()const override{return Position;}
	virtual void SetPosition(const int32 X,const int32 Y)override{Position=FVector2D(X,Y);}
	virtual void SetType(const EMouseCursor::Type InType)override{Type=InType;}
	virtual EMouseCursor::Type GetType()const override{return Type;}
	virtual void GetSize(int32& Width,int32& Height)const override{Width=Height=32;}
	virtual void Show(bool)override{}
	virtual void Lock(const RECT* const)override{}
	virtual void SetTypeShape(EMouseCursor::Type,void*)override{}
private:
	FVector2D Position=FVector2D::ZeroVector;EMouseCursor::Type Type=EMouseCursor::Default;
};
// The user's cursor is protected: a derived class may name the two, and a pointer to them is one of FSlateUser's.
struct FCursorOf:FSlateUser
{
	static TSharedPtr<ICursor> Get(const FSlateUser& User){return (User.*&FCursorOf::GetCursor)();}
	static void Set(FSlateUser& User,const TSharedPtr<ICursor>& Cursor){(User.*&FCursorOf::OverrideCursor)(Cursor);}
};
double GHeldUntil=0;	// the game's cursor stands in for the operator's until then
FVector2D GPointedAt=FVector2D::ZeroVector;
TWeakPtr<ICursor> GOperatorCursor;	// what the operator's mouse moves (the guard reads it: DescribeCursor)
bool IsOurs(const FVector2D& At){return FMath::Abs(At.X-GPointedAt.X)<=1.&&FMath::Abs(At.Y-GPointedAt.Y)<=1.;}
// The operator's mouse passing over this window meanwhile moves, presses and scrolls nothing in it: it would tear the
// control channel's drag off what it holds. A release goes through, so that no button of theirs is left down.
class FOperatorMouse:public IInputProcessor
{
public:
	virtual void Tick(const float,FSlateApplication&,TSharedRef<ICursor>)override{}
	virtual bool HandleMouseMoveEvent(FSlateApplication&,const FPointerEvent& E)override{return Theirs(E);}
	virtual bool HandleMouseButtonDownEvent(FSlateApplication&,const FPointerEvent& E)override{return Theirs(E);}
	virtual bool HandleMouseButtonDoubleClickEvent(FSlateApplication&,const FPointerEvent& E)override{return Theirs(E);}
	virtual bool HandleMouseWheelOrGestureEvent(FSlateApplication&,const FPointerEvent& E,const FPointerEvent*)override{return Theirs(E);}
	virtual const TCHAR* GetDebugName()const override{return TEXT("OKOperatorMouse");}
private:
	static bool Theirs(const FPointerEvent& E){return !E.IsTouchEvent()&&!IsOurs(FVector2D(E.GetScreenSpacePosition()));}
};
void UseGameCursor()
{
	const TSharedPtr<FSlateUser> User=FSlateApplication::Get().GetCursorUser();
	static TWeakPtr<ICursor> Ours;
	if(!User||(Ours.IsValid()&&FCursorOf::Get(*User)==Ours.Pin()))return;
	const TSharedPtr<ICursor> Own=FCursorOf::Get(*User);
	const TSharedRef<FGameCursor> Mine=MakeShared<FGameCursor>();
	// OK_UI_MOUSE_REVERSE=1 (the guard's reverse): the cursor is moved as it was before 2026-12-24. What it moves is a stand-in
	// that passes for the operator's, so that proving it moves nobody's.
	static const bool bReverse=!FPlatformMisc::GetEnvironmentVariable(TEXT("OK_UI_MOUSE_REVERSE")).IsEmpty();
	if(bReverse&&Own){const FVector2D At=Own->GetPosition();Mine->SetPosition(int32(At.X),int32(At.Y));}
	GOperatorCursor=bReverse?TSharedPtr<ICursor>(Mine):Own;
	Ours=Mine;FCursorOf::Set(*User,Mine);
	const TSharedRef<FOperatorMouse> Filter=MakeShared<FOperatorMouse>();
	FSlateApplication::Get().RegisterInputPreProcessor(Filter,0);
	FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateLambda([Own,Mine,Filter,Weak=TWeakPtr<FSlateUser>(User)](float)
	{
		if(!FSlateApplication::IsInitialized())return false;
		if(FPlatformTime::Seconds()<GHeldUntil||bReverse)return true;
		FSlateApplication::Get().UnregisterInputPreProcessor(Filter);
		if(const auto At=Weak.Pin())if(FCursorOf::Get(*At)==Mine)FCursorOf::Set(*At,Own);
		return false;
	}),0.1f);
}
// `Hold`: seconds the pointer stays there for the game. Without a window there is no other mouse to give it back to.
void PointTo(const FVector2D& Absolute,double Hold)
{
	FSlateApplication& App=FSlateApplication::Get();
	UseGameCursor();
	GHeldUntil=FPlatformTime::Seconds()+(App.IsRenderingOffScreen()?600.:Hold);GPointedAt=Absolute;
	App.SetCursorPos(Absolute);
}
FPointerEvent Pointer(const FVector2D& Absolute,const FKey& Effecting,float Wheel=0.f)
{
	FSlateApplication& App=FSlateApplication::Get();
	return FPointerEvent(App.GetUserIndexForMouse(),FSlateApplicationBase::CursorPointerIndex,Absolute,GLastAbsolute,GPressed,Effecting,Wheel,App.GetModifierKeys());
}
bool Move(const FVector2D& Pixel)
{
	FVector2D Absolute;if(!FSlateApplication::IsInitialized()||!ToAbsolute(Pixel,Absolute))return false;
	FSlateApplication& App=FSlateApplication::Get();
	PointTo(Absolute,GPressed.IsEmpty()?1.:30.);
	const FPointerEvent Event=Pointer(Absolute,EKeys::Invalid);
	App.ProcessMouseMoveEvent(Event);GLastAbsolute=Absolute;
	return true;
}
bool Button(const FVector2D& Pixel,const FKey& Key,bool bDown,bool bDouble=false)
{
	FVector2D Absolute;if(!FSlateApplication::IsInitialized()||!ToAbsolute(Pixel,Absolute))return false;
	FSlateApplication& App=FSlateApplication::Get();
	if(bDown)GPressed.Add(Key);else GPressed.Remove(Key);
	PointTo(Absolute,GPressed.IsEmpty()?1.:30.);
	const FPointerEvent Event=Pointer(Absolute,Key);
	if(!bDown)return App.ProcessMouseButtonUpEvent(Event);
	return bDouble?App.ProcessMouseButtonDoubleClickEvent(nullptr,Event):App.ProcessMouseButtonDownEvent(nullptr,Event);
}
// Steps run one per tick, so the UI sees the pointer arrive, the press and the release in separate frames (DreamGUI reads
// its pointer once a frame: a press and release in the same frame clicked nothing).
void RunSteps(TArray<TFunction<void()>> Steps)
{
	if(Steps.IsEmpty())return;
	struct FRun{TArray<TFunction<void()>> Steps;int32 Next=0;};
	TSharedRef<FRun> Run=MakeShared<FRun>();Run->Steps=MoveTemp(Steps);
	Run->Steps[Run->Next++]();
	if(Run->Next>=Run->Steps.Num())return;
	FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateLambda([Run](float){Run->Steps[Run->Next++]();return Run->Next<Run->Steps.Num();}),0.03f);
}
}

namespace OKSlateInput
{
bool ParseModifiers(const TArray<FString>& Names,FModifiers& Out,FString& Error)
{
	for(const FString& Raw:Names)
	{
		const FString N=Raw.ToLower();
		if(N==TEXT("shift"))Out.bShift=true;
		else if(N==TEXT("ctrl")||N==TEXT("control"))Out.bCtrl=true;
		else if(N==TEXT("alt"))Out.bAlt=true;
		else if(N==TEXT("cmd")||N==TEXT("command"))Out.bCmd=true;
		else{Error=FString::Printf(TEXT("unknown modifier %s (shift, ctrl, alt, cmd)"),*Raw);return false;}
	}
	return true;
}

bool KeyDown(const FKey& Key,const FModifiers& Modifiers)
{
	if(!Key.IsValid())return false;
	FModifiers Held;
	for(const FKey& M:ModifierKeys(Modifiers))
	{
		if(M==EKeys::LeftControl)Held.bCtrl=true;else if(M==EKeys::LeftAlt)Held.bAlt=true;else if(M==EKeys::LeftShift)Held.bShift=true;else Held.bCmd=true;
		SendKey(M,StateOf(Held),true);
	}
	const bool bTaken=SendKey(Key,StateOf(Modifiers),true);
	if(const TCHAR C=CharOfKey(Key);C&&!Modifiers.bCtrl&&!Modifiers.bAlt&&!Modifiers.bCmd)SendChar(C,StateOf(Modifiers));
	return bTaken;
}
bool KeyUp(const FKey& Key,const FModifiers& Modifiers)
{
	if(!Key.IsValid())return false;
	const bool bTaken=SendKey(Key,StateOf(Modifiers),false);
	FModifiers Held=Modifiers;TArray<FKey> Mods=ModifierKeys(Modifiers);
	for(int32 I=Mods.Num()-1;I>=0;--I)
	{
		const FKey& M=Mods[I];
		if(M==EKeys::LeftControl)Held.bCtrl=false;else if(M==EKeys::LeftAlt)Held.bAlt=false;else if(M==EKeys::LeftShift)Held.bShift=false;else Held.bCmd=false;
		SendKey(M,StateOf(Held),false);
	}
	return bTaken;
}
bool TapKey(const FKey& Key,const FModifiers& Modifiers)
{
	const bool bTaken=KeyDown(Key,Modifiers);
	KeyUp(Key,Modifiers);
	return bTaken;
}

void TypeText(const FString& Text,bool bKeyEvents)
{
	// A symbol typed with Shift on a US keyboard is that key with Shift held, as a real keyboard sends it (":" is Shift +
	// Semicolon): a field that reads keys rather than characters (DreamGUI's key table, 2026-11-18) dropped ":" when it
	// came as a Colon key no keyboard sends.
	static const FString Shifted=TEXT("!@#$%^&*()_+{}|:\"<>?~"),Unshifted=TEXT("1234567890-=[]\\;',./`");
	for(const TCHAR C:Text)
	{
		int32 At=INDEX_NONE;Shifted.FindChar(C,At);
		FModifiers M;M.bShift=FChar::IsUpper(C)||At!=INDEX_NONE;
		const FKey Key=bKeyEvents?KeyOfChar(At!=INDEX_NONE?Unshifted[At]:C):EKeys::Invalid;
		if(Key.IsValid())SendKey(Key,StateOf(M),true);
		SendChar(C==TEXT('\n')?TEXT('\r'):C,StateOf(M));
		if(Key.IsValid())SendKey(Key,StateOf(M),false);
	}
}

void PointAt(const FVector2D& Absolute,double HoldSeconds){if(FSlateApplication::IsInitialized())PointTo(Absolute,HoldSeconds);}
bool MouseMove(const FVector2D& Pixel){return Move(Pixel);}
bool MouseDown(const FVector2D& Pixel,const FKey& B){return Move(Pixel)&&(Button(Pixel,B,true),true);}
bool MouseUp(const FVector2D& Pixel,const FKey& B){return Move(Pixel)&&(Button(Pixel,B,false),true);}
bool MouseClick(const FVector2D& Pixel,const FKey& B,bool bDouble)
{
	FVector2D Probe;if(!ToAbsolute(Pixel,Probe))return false;
	TArray<TFunction<void()>> Steps;
	Steps.Add([Pixel](){Move(Pixel);});
	Steps.Add([Pixel,B](){Button(Pixel,B,true);});
	Steps.Add([Pixel,B](){Button(Pixel,B,false);});
	// A double click is a press, release, then the platform's double-click event and its release.
	if(bDouble){Steps.Add([Pixel,B](){Button(Pixel,B,true,true);});Steps.Add([Pixel,B](){Button(Pixel,B,false);});}
	RunSteps(MoveTemp(Steps));
	return true;
}
bool MouseDrag(const FVector2D& From,const FVector2D& To,const FKey& B,int32 Count)
{
	FVector2D Probe;if(!ToAbsolute(From,Probe))return false;
	Count=FMath::Clamp(Count,1,240);
	TArray<TFunction<void()>> Steps;
	Steps.Add([From](){Move(From);});
	Steps.Add([From,B](){Button(From,B,true);});
	for(int32 I=1;I<=Count;++I){const FVector2D At=FMath::Lerp(From,To,double(I)/Count);Steps.Add([At](){Move(At);});}
	Steps.Add([To,B](){Button(To,B,false);});
	RunSteps(MoveTemp(Steps));
	return true;
}
bool MouseWheel(const FVector2D& Pixel,float Notches)
{
	FVector2D Absolute;if(!FSlateApplication::IsInitialized()||!Move(Pixel)||!ToAbsolute(Pixel,Absolute))return false;
	FSlateApplication::Get().ProcessMouseWheelOrGestureEvent(Pointer(Absolute,EKeys::Invalid,Notches),nullptr);
	return true;
}

bool IsEditing(){for(TObjectIterator<UUITextInput> It;It;++It)if(It->IsInputActive())return true;return false;}
TSharedRef<FJsonObject> DescribeFocus()
{
	TSharedRef<FJsonObject> O=MakeShared<FJsonObject>();
	if(FSlateApplication::IsInitialized())
	{
		FSlateApplication& App=FSlateApplication::Get();
		const TSharedPtr<SWidget> Focus=App.GetKeyboardFocusedWidget();
		O->SetStringField(TEXT("slate_focus"),Focus.IsValid()?Focus->GetTypeAsString():FString());
		O->SetStringField(TEXT("slate_focus_name"),Focus.IsValid()?Focus->ToString():FString());
		// From the focused widget up to the window: tells a UMG control (SObjectWidget above it) from the game viewport.
		TArray<TSharedPtr<FJsonValue>> Path;
		for(TSharedPtr<SWidget> W=Focus;W.IsValid()&&Path.Num()<40;W=W->GetParentWidget())Path.Add(MakeShared<FJsonValueString>(W->GetTypeAsString()));
		O->SetArrayField(TEXT("slate_focus_path"),Path);
		bool bViewport=false;
		if(GEngine&&GEngine->GameViewport){if(TSharedPtr<SViewport> V=GEngine->GameViewport->GetGameViewportWidget())bViewport=Focus==V;}
		O->SetBoolField(TEXT("game_viewport_has_focus"),bViewport);
		TArray<TSharedPtr<FJsonValue>> Mouse;for(const FKey& K:App.GetPressedMouseButtons())Mouse.Add(MakeShared<FJsonValueString>(K.ToString()));
		O->SetArrayField(TEXT("mouse_buttons_down"),Mouse);
		// Desktop pixels: where ui_mouse last pointed, and where the operator's own cursor is.
		const auto Place=[](const FVector2D& P){TArray<TSharedPtr<FJsonValue>> A;A.Add(MakeShared<FJsonValueNumber>(P.X));A.Add(MakeShared<FJsonValueNumber>(P.Y));return A;};
		O->SetArrayField(TEXT("game_cursor"),Place(GPointedAt));
		if(const auto Theirs=GOperatorCursor.Pin())O->SetArrayField(TEXT("operator_cursor"),Place(Theirs->GetPosition()));
	}
	// DreamGUI's fields take keys from its own Slate input source, not from Slate's focus: the ones being edited now.
	TArray<TSharedPtr<FJsonValue>> Editing;
	for(TObjectIterator<UUITextInput> It;It;++It)
	{
		if(!It->IsInputActive())continue;
		TSharedRef<FJsonObject> F=MakeShared<FJsonObject>();
		UDreamWidget* Owner=It->GetWidget();
		F->SetStringField(TEXT("widget"),Owner?Owner->GetPathName():It->GetPathName());
		F->SetStringField(TEXT("text"),It->GetText());
		Editing.Add(MakeShared<FJsonValueObject>(F));
	}
	O->SetArrayField(TEXT("dreamgui_editing"),Editing);
	return O;
}
}
