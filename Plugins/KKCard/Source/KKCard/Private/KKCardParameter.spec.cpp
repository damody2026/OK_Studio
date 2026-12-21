#include "KKCardReader.h"
#include "KKCardWriter.h"
#include "KKCardTypes.h"
#include "KKMsgpack.h"
#include "Misc/AutomationTest.h"
#include "Misc/Paths.h"
#include "HAL/PlatformMisc.h"

#if WITH_DEV_AUTOMATION_TESTS

// The maker's character parameters, read and written back. Two things are asserted here because a save writes them
// now: that a float32 field (`voiceRate` is one, tag 0xca in every card measured) comes back as the number the bytes
// say, and that a field the block does not carry reads as -1 so the writer leaves it out.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FKKCardParameterReadTest,"OpenKoikatsu.Card.ParameterFields",EAutomationTestFlags::EditorContext|EAutomationTestFlags::EngineFilter)
bool FKKCardParameterReadTest::RunTest(const FString& Parameters)
{
	// A Parameter block built by hand, in the shape the game writes: names, sex, personality, the four byte fields and
	// voiceRate as float32. 0x3f34068c is 0.7032249, the value measured in a real card.
	FKKMsgValue Root;
	Root.Kind = EKKMsgKind::Map;
	MsgSetString(Root, TEXT("lastname"), TEXT("fin"));
	MsgSetString(Root, TEXT("firstname"), TEXT("one"));
	MsgSetString(Root, TEXT("nickname"), TEXT("nick"));
	MsgSetInt(Root, TEXT("sex"), 1);
	MsgSetInt(Root, TEXT("personality"), 5);
	MsgSetInt(Root, TEXT("bloodType"), 2);
	MsgSetInt(Root, TEXT("birthMonth"), 11);
	MsgSetInt(Root, TEXT("birthDay"), 11);
	MsgSetInt(Root, TEXT("clubActivities"), 7);
	MsgSetFloat(Root, TEXT("voiceRate"), 0.7032249);

	TArray<uint8> Bytes;
	FString Error;
	TestTrue(TEXT("the block encodes"), PackMsgpack(Root, Bytes, Error));
	FKKMsgValue Back;
	TestTrue(TEXT("the block decodes"), UnpackMsgpack(Bytes.GetData(), Bytes.Num(), Back, Error));
	const FKKMsgValue* Rate = Back.Find(TEXT("voiceRate"));
	TestNotNull(TEXT("voiceRate is in the decoded block"), Rate);
	if (Rate)
	{
		// This is the assertion the reader depends on: a float field comes back as its number, not as zero.
		TestTrue(TEXT("voiceRate decodes to the number that was written"), FMath::IsNearlyEqual(Rate->AsFloat(.5f), 0.7032249f, 1e-5f));
	}
	TestEqual(TEXT("bloodType decodes"), Back.Find(TEXT("bloodType")) ? Back.Find(TEXT("bloodType"))->AsInt(-1) : -1, 2);
	TestNull(TEXT("a field nothing wrote is absent, not zero"), Back.Find(TEXT("hairColorKind")));

	// And the same through a real card when one is pointed at (OK_CARD_PARAMETER_TEST=<png>): the card is the user's,
	// so it is never in the repository and the test is a no-op without it.
	const FString CardPath = FPlatformMisc::GetEnvironmentVariable(TEXT("OK_CARD_PARAMETER_TEST"));
	if (!CardPath.IsEmpty())
	{
		FKKCharacterFile File;
		FString ReadError;
		if (TestTrue(TEXT("the card reads"), UKKCardReader::LoadFromFile(CardPath, File, ReadError)))
		{
			AddInfo(FString::Printf(TEXT("%s: voiceRate=%f personality=%d bloodType=%d birth=%d/%d club=%d nickname=%s"),
				*CardPath, File.VoiceRate, File.Personality, File.BloodType, File.BirthMonth, File.BirthDay, File.Club, *File.Nickname));
			TestTrue(TEXT("voiceRate is not the zero that means nothing was read"), File.VoiceRate > 0.f);

			// The reader does not save the card it read: it saves, hands the file to ok-extract, reads the result
			// back, and saves THAT. So the round trip is what has to keep the value, not the single read above
			// (2026-12-18: an untouched save wrote voiceRate 0 over a card that carried 0.7032).
			const FString Round = FPaths::ProjectSavedDir() / TEXT("Tests") / TEXT("card-parameter-roundtrip.png");
			FString SaveError;
			if (TestTrue(TEXT("the card saves"), UKKCardWriter::SaveWithEdits(File, Round, SaveError)))
			{
				FKKCharacterFile Again;
				if (TestTrue(TEXT("the saved card reads"), UKKCardReader::LoadFromFile(Round, Again, ReadError)))
				{
					AddInfo(FString::Printf(TEXT("after save: voiceRate=%f personality=%d bloodType=%d birth=%d/%d club=%d"),
						Again.VoiceRate, Again.Personality, Again.BloodType, Again.BirthMonth, Again.BirthDay, Again.Club));
					TestTrue(TEXT("voiceRate survives save and reload"), FMath::IsNearlyEqual(Again.VoiceRate, File.VoiceRate, 1e-6f));
					TestEqual(TEXT("personality survives save and reload"), Again.Personality, File.Personality);
					TestEqual(TEXT("bloodType survives save and reload"), Again.BloodType, File.BloodType);
					TestEqual(TEXT("club survives save and reload"), Again.Club, File.Club);
					TestTrue(TEXT("untouched maker numbers survive"), Again.MakerNumbers.OrderIndependentCompareEqual(File.MakerNumbers));
					TestTrue(TEXT("untouched maker flags survive"), Again.MakerFlags.OrderIndependentCompareEqual(File.MakerFlags));
					TestTrue(TEXT("untouched interest slots survive"), Again.MakerInterests==File.MakerInterests);
				}

				// An untouched field is not written at all, so even a value that is wrong in memory stays off the
				// card; and a marked one is written. This is the pair that matters: the first half is what went
				// wrong on 2026-12-18, the second is the feature it must not cost.
				FKKCharacterFile Wrong = File;
				Wrong.VoiceRate = 0.f;
				Wrong.Club = 99;
				const FString Untouched = FPaths::ProjectSavedDir() / TEXT("Tests") / TEXT("card-parameter-untouched.png");
				FKKCharacterFile Read;
				if (TestTrue(TEXT("a card with wrong in-memory values saves"), UKKCardWriter::SaveWithEdits(Wrong, Untouched, SaveError))
					&& TestTrue(TEXT("it reads"), UKKCardReader::LoadFromFile(Untouched, Read, ReadError)))
				{
					TestTrue(TEXT("an unmarked voiceRate does not reach the card"), FMath::IsNearlyEqual(Read.VoiceRate, File.VoiceRate, 1e-6f));
					TestEqual(TEXT("an unmarked club does not reach the card"), Read.Club, File.Club);
				}
				Wrong.EditedParameters = int32(EKKParameterEdit::VoiceRate) | int32(EKKParameterEdit::Club);
				Wrong.VoiceRate = .25f;
				if (TestTrue(TEXT("a marked edit saves"), UKKCardWriter::SaveWithEdits(Wrong, Untouched, SaveError))
					&& TestTrue(TEXT("it reads"), UKKCardReader::LoadFromFile(Untouched, Read, ReadError)))
				{
					TestTrue(TEXT("a marked voiceRate reaches the card"), FMath::IsNearlyEqual(Read.VoiceRate, .25f, 1e-6f));
					TestEqual(TEXT("a marked club reaches the card"), Read.Club, 99);
				}

				FKKCharacterFile MakerEdited=File;
				if(const bool* Original=File.MakerFlags.Find(TEXT("attribute.friendly")))
				{
					MakerEdited.MakerFlags[TEXT("attribute.friendly")]=!*Original;
					MakerEdited.EditedMakerFields.Add(TEXT("attribute.friendly"));
				}
				if(MakerEdited.MakerNumbers.Contains(TEXT("aggressive")))
				{
					int32& Aggressive=MakerEdited.MakerNumbers[TEXT("aggressive")];
					Aggressive=Aggressive==5?-5:5;
					MakerEdited.EditedMakerFields.Add(TEXT("aggressive"));
				}
				if(MakerEdited.MakerInterests.IsValidIndex(0))
				{
					MakerEdited.MakerInterests[0]=MakerEdited.MakerInterests[0]==INDEX_NONE?0:INDEX_NONE;
					MakerEdited.bMakerInterestsEdited=true;
				}
				if(TestTrue(TEXT("maker settings save"),UKKCardWriter::SaveWithEdits(MakerEdited,Untouched,SaveError))
					&&TestTrue(TEXT("maker settings reload"),UKKCardReader::LoadFromFile(Untouched,Read,ReadError)))
				{
					TestTrue(TEXT("edited maker numbers survive"),Read.MakerNumbers.OrderIndependentCompareEqual(MakerEdited.MakerNumbers));
					TestTrue(TEXT("edited maker flags survive"),Read.MakerFlags.OrderIndependentCompareEqual(MakerEdited.MakerFlags));
					TestTrue(TEXT("edited interests survive"),Read.MakerInterests==MakerEdited.MakerInterests);
				}

				// A nickname is not one of the marked fields -- it has always been written from the box -- so the
				// "nothing was edited, leave the block alone" shortcut must not swallow it.
				FKKCharacterFile Renamed = File;
				Renamed.Nickname = TEXT("saved nickname");
				if (TestTrue(TEXT("a renamed card saves"), UKKCardWriter::SaveWithEdits(Renamed, Untouched, SaveError))
					&& TestTrue(TEXT("it reads"), UKKCardReader::LoadFromFile(Untouched, Read, ReadError)))
				{
					TestEqual(TEXT("the nickname reaches the card"), Read.Nickname, FString(TEXT("saved nickname")));
					TestTrue(TEXT("and voiceRate is still the card's own"), FMath::IsNearlyEqual(Read.VoiceRate, File.VoiceRate, 1e-6f));
				}
			}
		}
	}
	return true;
}

#endif
