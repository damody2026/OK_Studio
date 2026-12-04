-- 攻略 R2 #40: the differences between the committed city place tables and what Tools/build_street_city_places.lua +
-- Tools/export_street_city_game_places.lua regenerate from their inputs, each with the commit that made it and why the
-- inputs do not have it. Tools/tests/street_city_places_drift.lua fails on any difference not here and on any entry
-- here that is gone. Fixing #40 (the hand edits into the generator's inputs) means taking entries out, not adding.
-- Counted 2026-12-04 at 297f24a22: 71 anchor ids, 5 + 4 places.
return {
  anchors = {
    { commit = '309315322', why = 'trash cans moved off the north wall by the exporter after the build; the build names them before the move, so the regenerated rows carry the same 36 positions under other numbers (rename only)',
      rename_only = true, ids = {
      'cafeteria.trash7', 'cafeteria.trash8', 'campus_ad.trash6', 'campus_ad.trash8', 'campus_e1.trash10', 'campus_e1.trash7',
      'campus_e1.trash8', 'campus_e1.trash9', 'campus_ee.trash10', 'campus_ee.trash6', 'campus_ib.trash6', 'campus_ib.trash7',
      'campus_ib.trash8', 'campus_ma.trash10', 'campus_ma.trash6', 'campus_ma.trash9', 'campus_rb.trash10', 'campus_rb.trash6',
      'campus_rb.trash9', 'campus_sports.trash11', 'campus_sports.trash9', 'campus_t1.trash10', 'campus_t1.trash7',
      'campus_t1.trash8', 'campus_t1.trash9', 'campus_t2.trash7', 'campus_t2.trash8', 'campus_t4.trash7', 'campus_t4.trash8',
      'campus_t4.trash9', 'civic.trash10', 'civic.trash8', 'library.trash10', 'library.trash6', 'library.trash7', 'library.trash8' } },
    { commit = 'eaf83f474', why = 'hotel vanities brought down to their floors by the exporter after the build; same rows, other numbers (rename only)',
      rename_only = true, ids = {
      'hotel.vanity29', 'hotel.vanity30', 'hotel.vanity36', 'hotel.vanity38', 'hotel.vanity53', 'hotel.vanity54', 'hotel.vanity58',
      'hotel.vanity59', 'hotel.vanity68', 'hotel.vanity69', 'hotel.vanity77', 'hotel.vanity78', 'hotel.vanity79', 'hotel.vanity8',
      'hotel.vanity85', 'hotel.vanity86', 'hotel.vanity9' } },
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
    { commit = '(11-16 drift fix)', order_only = true, why = 'Docs/STREET_CITY_PLACES_BUILD_DRIFT.md: the rebuilt places.json lists these shops\' anchors in another order, names unchanged',
      ids = { 'bookstore', 'cafe', 'drinkshop', 'snack' } },
  },
}
