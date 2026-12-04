-- 攻略 R2 #40: the differences between the committed city place tables and what Tools/build_street_city_places.lua +
-- Tools/export_street_city_game_places.lua regenerate from their inputs, each with the commit that made it and why the
-- inputs do not have it. Tools/tests/street_city_places_drift.lua fails on any difference not here and on any entry
-- here that is gone. Fixing #40 (the hand edits into the generator's inputs) means taking entries out, not adding.
-- Counted 2026-12-04 at 297f24a22: 71 anchor ids, 5 + 4 places. Since #33 landed (the tables became the generator's own output,
-- these kept as committed): the renames of 309315322 (36 trash cans) and eaf83f474 (17 hotel vanities) and the four
-- shops' anchor order are gone, as the generator names and orders them now; 18 anchor ids and 5 places are left.
return {
  anchors = {
    { commit = '8a7bc4fc4', why = 'telescope photo spot turned to face the other way: a hand edit of the data, no input has it',
      ids = { 'observation.telescope' } },
    { commit = '5b6ec6e8f', why = 'department bear photo spot moved out of the plush: a hand edit of the data, no input has it',
      ids = { 'department.bear' } },
    { commit = 'af6be0b7c', why = 'map edit moved the fitting-room seats; seat-measured.json (keyed by anchor id) and the seat inputs still have the old furniture, so the regenerated seats get the old seat_pos and two ghost seats each come back at the old spots (seat5, seat6)',
      ids = { 'swimwear.seat', 'swimwear.seat2', 'swimwear.seat5', 'swimwear.seat6',
              'clothing_s10.seat', 'clothing_s10.seat2', 'clothing_s10.seat5', 'clothing_s10.seat6' } },
    { commit = '5d7083b25', why = 'map edit moved the waiting bench to the front room; the same stale seat inputs give old seat_pos and ghost seats at the old bench (seat4 reuses the name 2ce023ffb freed, seat8, seat9)',
      ids = { 'clinic_beauty.seat', 'clinic_beauty.seat2', 'clinic_beauty.seat4', 'clinic_beauty.seat6', 'clinic_beauty.seat7',
              'clinic_beauty.seat8', 'clinic_beauty.seat9', 'clinic_beauty.wait' } },
  },
  places = {
    { commit = 'af6be0b7c', why = 'the fitting-room seats above', ids = { 'swimwear', 'clothing_s10' } },
    { commit = '5d7083b25', why = 'the waiting bench above', ids = { 'clinic_beauty' } },
    { commit = '5b6ec6e8f', why = 'the bear above (its anchors also come in another order)', ids = { 'department' } },
    { commit = '8a7bc4fc4', why = 'the telescope above', ids = { 'observation' } },
  },
}
