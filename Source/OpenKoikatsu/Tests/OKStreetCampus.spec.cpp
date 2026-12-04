// Campus rules (Docs/STREET_SOCIAL_CAMPUS_PLAN.md): terms, timetables, exam scores, study and expulsion.
#include "../OKStreetSocialCampus.h"
#include "Misc/AutomationTest.h"

#if WITH_DEV_AUTOMATION_TESTS
// Terms, timetables, grades and study are game rules (Tools/ok-rules campus.rs / academics.rs, cargo test).

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKStreetCampusStudyTest, "OpenKoikatsu.StreetSocial.Campus.Save", EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKStreetCampusStudyTest::RunTest(const FString&)
{
 // Save round trip.
 FOKStreetAcademic A; A.Dept = TEXT("csie"); A.Status = TEXT("leave"); A.Term = TEXT("2010-1"); A.Intelligence = 63.5f; A.LeaveUntil = TEXT("2010-2");
 // Six real courses: reading drops nameless rows and rows with the same name|weekday|slot (OKStreetReadAcademic), so the
 // fixture names every course. 資料結構（一） meets twice a week (same name, another weekday): both must stay. The seventh
 // row repeats the first exactly and must be dropped.
 struct FRow { const TCHAR* Name; int32 Weekday, Slot; };
 const FRow Rows[] = { {TEXT("資料結構（一）"), 1, 2}, {TEXT("資料結構（一）"), 3, 2}, {TEXT("線性代數"), 2, 1}, {TEXT("計算機概論"), 2, 3},
  {TEXT("英文（一）"), 4, 1}, {TEXT("體育"), 5, 4}, {TEXT("資料結構（一）"), 1, 2} };
 for (const FRow& R : Rows) { FOKStreetCourse& C = A.Courses.AddDefaulted_GetRef(); C.Name = R.Name; C.Weekday = R.Weekday; C.Slot = R.Slot; }
 A.Courses[0].Held = 5; A.Courses[0].Attended = 3; A.Courses[0].Midterm = 71; A.Transcript.Add(TEXT("2009-2|演算法（二）|72|85%"));
 FOKStreetAcademic B; OKStreetReadAcademic(OKStreetAcademicJson(A), B);
 TestEqual(TEXT("dept"), B.Dept, A.Dept); TestEqual(TEXT("status"), B.Status, A.Status); TestEqual(TEXT("leave"), B.LeaveUntil, A.LeaveUntil);
 TestEqual(TEXT("intelligence"), B.Intelligence, A.Intelligence);
 TestEqual(TEXT("courses: the exact repeat is dropped, the same course on another weekday stays"), B.Courses.Num(), 6);
 if (B.Courses.Num() < 2) return true;
 TestEqual(TEXT("second meeting of the same course kept"), B.Courses[1].Weekday, 3);
 TestEqual(TEXT("attendance"), B.Courses[0].Attended, 3); TestEqual(TEXT("midterm"), B.Courses[0].Midterm, 71.f); TestEqual(TEXT("transcript"), B.Transcript.Num(), 1);
 return true;
}
#endif
