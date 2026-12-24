#pragma once

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* 0 = success. err_buf is UTF-8, may be null. */
int32_t ok_extract_card(
	const char* game_root_utf8,
	const char* card_path_utf8,
	const char* out_dir_utf8,
	char* err_buf,
	int32_t err_cap);

int32_t ok_extract_card_outfit(
	const char* game_root_utf8,
	const char* card_path_utf8,
	const char* out_dir_utf8,
	int32_t outfit_index,
	char* err_buf,
	int32_t err_cap);

typedef struct OkSession OkSession;
/* Independent live role preserving the source editor's unsaved geometry. */
OkSession* ok_session_clone_interaction(const OkSession* source);
/* Shared authored definition; no APNG layout changes. Prepare is transactional.
   Hit forces are count xyz triplets in native Unity world coordinates. */
int32_t ok_body_reaction_prepare(OkSession*,const char* root,const uint8_t* json,int32_t len,char* error,int32_t error_cap);
/* The same by the thread that opened the session; the next ok_body_reaction_prepare of it takes the result as it is, once. */
int32_t ok_body_reaction_prepare_ahead(OkSession*,const char* root,const uint8_t* json,int32_t len,char* error,int32_t error_cap);
int32_t ok_body_reaction_hit(OkSession*,int32_t id,const float* forces,int32_t count,float weight);
int32_t ok_body_reaction_hit_with_release(OkSession*,int32_t id,const float* forces,int32_t count,float weight,uint8_t release_mask);
int32_t ok_body_reaction_clear(OkSession*);
int32_t ok_body_reaction_is_playing(OkSession*);
int32_t ok_common_interaction_poses(const char* root,char* out,int32_t capacity);
int32_t ok_card_outfit_gaps(const char* game,const char* card,char* out,int32_t capacity);
/* The base library's mods index (<lib>/mods_index.db): guid<TAB>version<TAB>path relative to mods/, one per line.
 * out null or capacity 0 returns the size to allocate. The reader builds its installed-mods index from this. */
int32_t ok_library_mod_guids(const char* library,char* out,int32_t capacity);
int32_t ok_installed_mods_prepare(const char* mods_dir, int32_t force, char* out, int32_t capacity);
int32_t ok_installed_mods_guids(const char* mods_dir, char* out, int32_t capacity);
int64_t ok_installed_mods_built_at(const char* mods_dir);
/* The resource pack / program compatibility gate as JSON (src/resources.rs): {"ok":bool,"resources":{...},
 * "program":{...},"problems":[{"id","level","what","fix","fixable_locally","command"}]}. library null or empty uses
 * the configured base library. The gate is applied in Rust when a library is activated; this is for the screen.
 * out null or capacity 0 returns the size to allocate. */
int32_t ok_resources_check(const char* library,char* out,int32_t capacity);
int32_t ok_clothing_transition(const char* root,const char* card,int32_t outfit,const uint8_t* previous,int32_t kind,uint8_t* out,char* error,int32_t error_cap);
/* OK clothes (.okclothes). op 0 import coordinate card a; 1 export outfit of card a; 2 wear okclothes b as outfit of card a. Writes out; summary or error in msg. */
int32_t ok_clothes_file(int32_t op,const char* a,const char* b,int32_t outfit,const char* out,char* msg,int32_t msg_cap);
/* Breeding. op 0: the child of cards a (mother) and b (father) from seed, written to out; 1: card a shown by picture b (PNG), written to out. Summary or error in msg. */
int32_t ok_breed_file(int32_t op,const char* a,const char* b,uint64_t seed,const char* out,char* msg,int32_t msg_cap);
/* GUIDs (one per line in msg) an original card names that its open finds in no zipmod; 0, or -1 and the error.
   _in asks the named installation; pass the one the open used (FOkSession::Open's effective game root), or "" / NULL
   for OK_GAME_ROOT. Without it a card kept inside another installation opens from that one and this answered about
   the configured one -- two trees, one screen. */
int32_t ok_card_absent_mods(const char* card, char* msg, int32_t cap);
int32_t ok_card_absent_mods_in(const char* game, const char* card, char* msg, int32_t cap);
/* Where the player's game is when the settings do not say: the card's own folder, else the folder the library's mod
   index was built from. `card` may be null. `current` is the folder the settings hold now (may be null): a real
   installation (abdata + UserData) answers -1 "nothing to find", anything else -- gone, moved, or never an
   installation -- is searched past, so a wrong setting is not permanent. Writes "<game path>\n<which step found it>"
   and returns 0; -1 with the reason in `msg` when there is nothing to answer. Searches no disk. */
int32_t ok_discover_installation(const char* card, const char* lib, const char* current, char* msg, int32_t cap);
/* One mod's section of a card's okMx: get returns the data length (> cap: nothing copied), -2 none, -1 error; set
   (remove != 0 removes) returns 0 or -1. The card file is rewritten in place, its identity kept. */
int32_t ok_card_mod_section_get(const char* card, const char* mod_id, uint32_t* version, uint8_t* data, int32_t cap, char* error, int32_t error_cap);
int32_t ok_card_mod_section_set(const char* card, const char* mod_id, uint32_t version, const uint8_t* data, int32_t len, int32_t remove, char* error, int32_t error_cap);
int32_t ok_okcard_make(const char* game, const char* card, const char* out, char* msg, int32_t cap);
/* Preserve coordinate numbering and record resources for the explicitly selected outfit. */
int32_t ok_okcard_make_outfit(const char* game, const char* card, const char* out, int32_t outfit, char* msg, int32_t cap);
/* The OK card opened from itself alone, in another process: {"state":"opens"|"lacks"|"other"|"unchecked","outfits":{"0":
   {"parts":["top"],"other":1}},"why":""}. Returns the length, -1 when it does not fit. Off the game thread. */
int32_t ok_okcard_check(const char* card, char* out, int32_t cap);
/* Additive exact private-renderer palette. Matrices are row-major Unity
   world*bind transforms, including live sockets/implants/destroyed slots.
   Query with matrices=null, capacity=0 returns required matrix count.
   A successful copy returns the same count; errors return -1 and touch no
   output. Evaluate a native frame before querying dynamic renderers; an
   uninitialized simulation is rejected. View pointers are borrowed until
   session mutation/close. */
typedef struct OkSkinPaletteView {
 const float* positions;
 const float* normals;
 const float* tangents;
 const float* weights;
 const uint16_t* bone_idx;
 int32_t n_verts;
} OkSkinPaletteView;
int32_t ok_part_skin_palette(OkSession* s,int32_t part,OkSkinPaletteView* out,float* matrices,int32_t capacity);
/* Private GPU streams: skin/normalize first, then post16 placement/rot_normal.
 * Last matrix slot is identity fallback; authored bones are [0,count-1).
 * null matrices/capacity0 queries count; failed reads leave outputs untouched. */
int32_t ok_part_private_skin_stages(OkSession* s,int32_t part,OkSkinPaletteView* out,float* matrices,int32_t capacity,float* post16);
/* Source validation is cached per immutable rest geometry/palette layout.
 * Nonzero process-local revision is not serialized; clone/restore/replacement
 * or slot-count change invalidates it. Copy borrowed streams before session
 * mutation/free. Calls require a live session under the existing C ABI contract. */
uint64_t ok_part_private_skin_source_revision(OkSession* s,int32_t part);
int32_t ok_skin_display_except_private(OkSession* s,const int32_t* parts,const uint64_t* revisions,int32_t count);
/* Parts an owner draws on the GPU from their skin palettes (same validation; 1 = invalid, cleared): playback still
   solves their dynamics but no longer skins their vertices on the CPU. */
int32_t ok_session_set_scene_gpu_parts(OkSession* s,const int32_t* parts,const uint64_t* revisions,int32_t count);
int32_t ok_query_private_skin_geometry(OkSession* s,int32_t part);
int32_t ok_query_private_skin_geometry_batch(OkSession* s,const int32_t* parts,int32_t count);
int32_t ok_part_private_skin_stages_revision(OkSession* s,int32_t part,uint64_t expected_revision,OkSkinPaletteView* out,float* matrices,int32_t capacity,float* post16);
/* Read-only atomic batch, matrices concatenated in request order (counts*16).
   All counts/revisions must match; failure writes neither output buffer. */
int32_t ok_private_skin_stages_batch(const OkSession* s,const int32_t* parts,const uint64_t* revisions,const int32_t* counts,int32_t count,float* matrices,int32_t matrix_count,float* posts);
/* Exact native socket world matrix, row-major, Unity meters; error=-1. */
/* mode: 0 clears tracking, 1 looks at the target, 2 applies Maker's AWAY state. */
int32_t ok_set_head_look(OkSession* s,float x,float y,float z,int32_t mode);
/* Studio FK: count NUL-terminated bone names back to back, 3 floats (Unity local Euler degrees) each; count 0 clears. */
int32_t ok_session_set_fk(OkSession* s,const char* names,const float* euler,int32_t count);
/* KKPE / Timeline bone position (Unity local metres) & scale overrides; flags[i]: bit 1 = pos, bit 2 = scale; count 0 clears. */
int32_t ok_session_set_bone_pos_scale(OkSession* s,const char* names,const float* pos,const float* scale,const uint8_t* flags,int32_t count);
/* Find all part indices matching a SkinnedMeshRenderer name or path; returns total matches (writes up to cap). */
int32_t ok_session_renderer_parts(const OkSession* s,const char* renderer,int32_t* out_parts,int32_t cap);
/* Local rotation (Unity Euler degrees) of a body bone in the current pose; -1 when absent. */
int32_t ok_session_bone_euler(OkSession* s,const char* name,float* out3);
/* Studio IK (FullBodyBipedIK): prepare from the shared resources root; targets are effector indexes 0..8 (body, L/R
   shoulder, L/R thigh, L/R hand, L/R foot) with skeleton-space positions (Unity metres); count 0 clears. */
int32_t ok_session_apply_hairdeck(OkSession* s,const char* cards,const char* opts,char* out,int32_t cap);
/* HairDeck hair kept in a card (okHk): card with the hair of cards (empty: the card's own hair back), written to out. */
/* The HairDeck hair her card keeps (okHk) put on the session: 0 put on (report in out), 2 none, 1 error. */
int32_t ok_session_apply_card_hairdeck(OkSession* s,char* out,int32_t cap);
/* Session part indices of accessories that are not her hair (left out of a HairDeck face picture): up to cap into out;
   returns the count, -1 without a session. */
int32_t ok_session_non_hair_accessories(OkSession* s,int32_t* out,int32_t cap);
int32_t ok_card_hairdeck(const char* card,const char* cards,const char* opts,const char* out,char* msg,int32_t cap);
int32_t ok_session_prepare_studio_ik(OkSession* s,const char* root,char* err,int32_t cap);
int32_t ok_session_set_studio_ik(OkSession* s,const int32_t* effectors,const float* positions,int32_t count);
int32_t ok_session_set_studio_ik_pose(OkSession* s,const int32_t* effectors,const float* positions,const float* rotations,const uint8_t* enabled,int32_t count);
/* Studio IK weights 0..1, one per target of the last set_studio_ik(_pose) call (in its order); count 0: all 1. */
int32_t ok_session_set_studio_ik_weights(OkSession* s,const float* weights,int32_t count);
/* Studio IK arms pulling the body: pull >= 0 sets both arm chains (0: the arm alone reaches), < 0 the authored values. */
int32_t ok_session_set_studio_ik_arm_pull(OkSession* s,float pull);
/* Studio joint correction: ExpressionBone categories to run, bit i = ExpressionCategory i (0..9; 0x3ff all). */
int32_t ok_session_set_expression_mask(OkSession* s,uint32_t mask);
int32_t ok_session_set_studio_fixed_neck(OkSession* s,const float* rotations,int32_t count);
/* SaveAngle order: QL(4), QR(4), H0,H1,V0,V1; accepts only source NO_LOOK patterns. */
int32_t ok_session_set_studio_fixed_eyes(OkSession* s,const float* values,int32_t count,int32_t pattern,float* out_rates);
int32_t ok_session_ik_effector_position(OkSession* s,int32_t effector,float* out3);
/* KK Studio pose files (UserData/Studio/pose/*.dat) as JSON: read 0 ok / 1 error (message in out); write from JSON. */
int32_t ok_studio_pose_read(const char* path,char* out,int32_t cap);
/* KStudio scene import step 1: scene as JSON in out (characters' rebuilt KKS cards written to out_dir); 0 ok / 1 error. */
int32_t ok_studio_scene_export(const char* scene,const char* out_dir,char* out,int32_t cap);
/* Reads the library's shader_states.json again on a background thread when it is missing, older or from other game files (once per library). */
void ok_studio_shader_states_ensure(const char* game,const char* lib);
/* Unity local Euler degrees turned about the bone's own local axis (0 X, 1 Y, 2 Z); result in out3. */
int32_t ok_unity_euler_rotate(const float* euler3,int32_t axis,float degrees,float* out3);
/* Timeline FK: Unity Euler degrees t (0..1) of the way from a3 to b3 along the shortest arc. */
int32_t ok_unity_euler_slerp(const float* a3,const float* b3,float t,float* out3);
int32_t ok_unity_quat_to_euler(const float* q4,float* out3);
int32_t ok_studio_pose_write(const char* path,const char* json,char* err,int32_t cap);
/* PhysX secondary dynamics for this character: 1 = host solver (gallery menu, one-to-one, paired playback), 0 = built-in (default). */
int32_t ok_session_set_physx_secondary(OkSession* s,int32_t enabled);
int32_t ok_session_wardrobe_prepare(OkSession* s);
int32_t ok_session_wardrobe_strip(OkSession* s);
int32_t ok_session_wardrobe_first(OkSession* s);
int32_t ok_session_clothes_parts_shown(OkSession* s,const uint8_t* states,uint8_t* out,int32_t cap);
int32_t ok_session_wardrobe_body_mask(OkSession* s,int32_t top_state,uint8_t* out,int32_t cap);
/* ok_session_wardrobe_body_mask from her body's own (top state 0) mask, no session: thread-safe. */
int32_t ok_body_mask_for_top_state(const uint8_t* mask,int32_t len,int32_t top_state,uint8_t* out,int32_t cap);
int32_t ok_session_set_parts_hidden(OkSession* s,const uint8_t* mask,int32_t count);
int32_t ok_session_wardrobe_swap(OkSession* live,OkSession* donor,char* err,int32_t cap);
/* Whether an Unreal animation drives this body: 1 yes, 0 the session samples its game animation, -1 follow OK_UE_ANIM
   (process-wide; another actor loading may change it). */
int32_t ok_session_set_external_animation(OkSession* s,int32_t external);
int32_t ok_head_look_error(OkSession* s,float* out);
/* The end of his penis mesh now (the vertex farthest from cm_J_dan100_00), his skeleton space, Unity metres; out holds 3.
   J_dan109 draws in as he goes in, his penis does not. 1: no penis mesh. */
int32_t ok_penis_tip(OkSession* s,float* out);
/* How far tip (her skeleton space, Unity metres) is outside her skin in her current pose, unswollen: out[0] metres
   (negative inside), out[1] distance to the skin vertex that says so, out[2] how far target (the belly.bulge swell that
   moves that vertex most, written to target) moves it at weight 100. 1: no belly.bulge targets. */
int32_t ok_belly_bulge_past(OkSession* s,const float* tip,float* out,char* target,int32_t cap);
/* How her body's skin moves this frame to wrap his penis in her: at = her entrance, his glans, the way her belly faces
   (her skeleton space, metres, 9 floats; that way zero: read off her skin), radius his and a margin. Writes up to max (body vertex index, move in the mesh's own space, Unity
   metres, then the turn of its normal there: 6 floats each); returns how many there are, -1 on bad input. */
int32_t ok_belly_wrap_deltas(OkSession* s,const float* at,float radius,uint32_t* out_idx,float* out_d,uint32_t max);
/* This frame's wrap and clothes on the wrap worker, the session idle: at as ok_belly_wrap_deltas, wrap 0 her skin left
   alone, cover 0 her clothes left alone. 1 started, 0 the last one still runs, -1 bad input. */
int32_t ok_belly_wrap_start(OkSession* s,const float* at,float radius,int32_t wrap,int32_t cover);
/* Her wrap's vertex table built ahead on a thread of its own, the session idle (once; nothing when it is there). */
void ok_belly_wrap_prepare(OkSession* s);
/* The shaped baselines a static interaction frame would make first, made now (by the thread that owns the session). */
void ok_session_prepare_shaped_baselines(OkSession* s);
/* The finished job of ok_belly_wrap_start, the session idle: her body's moves as ok_belly_wrap_deltas (the count returned;
   -2 none ready, -1 bad input), her garments' as ok_cover_deltas (cloth_n), the garments to draw from their CPU vertices
   as ok_set_cover (cpu_n). */
int32_t ok_belly_wrap_take(OkSession* s,int32_t cover,uint32_t* out_idx,float* out_d,uint32_t max,uint32_t* cloth_part,uint32_t* cloth_idx,float* cloth_d,uint32_t cloth_max,uint32_t* cloth_n,int32_t* cpu_parts,uint32_t cpu_max,uint32_t* cpu_n);
/* Her clothes kept over her skin this frame (belly_bulge::cover_deltas): body_idx/body_d her body's skin moves as
   ok_belly_wrap_deltas gave them (n, may be 0). Writes up to max (part index, vertex index, move: 3 floats); returns the count. */
/* Her garments with their own rig kept over her skin as they are skinned on the CPU (on 1) or not (belly_bulge::set_cover);
   body moves as for ok_cover_deltas. Writes up to max of the garments it moves (part indices); returns the count. */
int32_t ok_set_cover(OkSession* s,int32_t on,const uint32_t* body_idx,const float* body_d,uint32_t n,int32_t* out_parts,uint32_t max);
/* on 1: ok_set_cover / ok_belly_wrap_take name only the garments that reach her pushing skin (the rest stay on the GPU
   route); 0 (default): all of her garments once one reaches (ok.HScene.ClothCoverSplit). */
void ok_cover_split(int32_t on);
int32_t ok_cover_deltas(OkSession* s,const uint32_t* body_idx,const float* body_d,uint32_t n,uint32_t* out_part,uint32_t* out_idx,float* out_d,uint32_t max);
/* Her thighs' and buttocks' jiggle dt seconds on (0 steps nothing and gives the moves again; gain 0 turns it off): her
   body's session part index in out_part, up to max (vertex index, move in the mesh's own space, 3 floats); returns the
   count, -2 none (no female body), -1 bad input. */
int32_t ok_thigh_jiggle(OkSession* s,float dt,float gain,int32_t* out_part,uint32_t* out_idx,float* out_d,uint32_t max);
/* Her clothes' share of the jiggle now (after ok_thigh_jiggle): up to max (session part index, vertex index, move in the
   mesh's own space, 3 floats) for her garments on her body skeleton; a vertex index of 0xFFFFFFFF marks a garment with
   its own rig to draw from its CPU vertices (moved there as it is skinned). Returns the count, -1 bad input. */
int32_t ok_thigh_jiggle_cloth(OkSession* s,uint32_t* out_part,uint32_t* out_idx,float* out_d,uint32_t max);
/* Her garments with their own rig stay on the GPU route while pushed over her skin / following her thighs' jiggle
   (cloth_gpu): on 1, 0 off (the CPU route). ok_cloth_gpu_moves: this pose's moves of one such garment, up to max
   (vertex, xyz in the session's Unity space after the placement correction, metres); returns the count, -1 bad input. */
void ok_cloth_px_set(int32_t mode); /* skirts/sleeves as PhysX cloth: 0 off (DynamicBone), 1 both, 2 skirts, 3 sleeves */
int32_t ok_cloth_px_part(OkSession* s, int32_t part); /* 1: this garment is PhysX cloth now (draw from CPU vertices) */
int32_t ok_cloth_px_stats(float* out, uint32_t max);
/* The furniture round her for her cloth, in her skeleton space (metres, Y up, root at 0); replaces the last, n 0 clears.
   kind 0 sphere (center, radius), 1 capsule (center, along rot's X axis, half_height between end centres, radius),
   2 box (center, rot, half). rot is x y z w. */
typedef struct OkClothSceneShape { uint32_t kind; float center[3]; float rot[4]; float half[3]; float radius; float half_height; } OkClothSceneShape;
void ok_cloth_px_scene(OkSession* s, const OkClothSceneShape* shapes, uint32_t n);
/* PhysX cloth host (OKPhysXSecondary): create(key, n, xyz[n], invMass[n], triN, tris[triN*3]); step(key, n, targets, capsules, capN, dt (<0 reset), out) */
void ok_set_physx_cloth(int32_t (*create)(uint64_t key, uint32_t n, const float* pos, const float* inv_mass, uint32_t tri_n, const uint32_t* tris, uint32_t flags),
	int32_t (*step)(uint64_t key, uint32_t n, const float* targets, const float* prev, const void* capsules, uint32_t cap_n, float dt, float* out),
	void (*release)(uint64_t key));
/* The same cloth on NVIDIA FleX (OKFlexCloth): as ok_set_physx_cloth, plus bind(key, session) before each create and
   body(session, nv, xyz[nv], nt, tris[nt*3]) with her posed body each frame. */
void ok_set_flex_cloth(int32_t (*create)(uint64_t key, uint32_t n, const float* pos, const float* inv_mass, uint32_t tri_n, const uint32_t* tris, uint32_t flags),
	int32_t (*step)(uint64_t key, uint32_t n, const float* targets, const float* prev, const void* capsules, uint32_t cap_n, float dt, float* out),
	void (*release)(uint64_t key), void (*bind)(uint64_t key, uint64_t session),
	void (*body)(uint64_t session, uint32_t nv, const float* pos, uint32_t nt, const uint32_t* tris));
void ok_cloth_px_solver(int32_t solver); /* which host simulates the cloth: 0 PhysX, 1 NVIDIA FleX (a change starts every cloth over) */
void ok_cloth_gpu_set(int32_t on); /* 2: the push and the jiggle themselves on the GPU (ClothCover.usf) */
int32_t ok_cloth_gpu_job(OkSession* s,int32_t part);
int32_t ok_cloth_gpu_field(OkSession* s,uint32_t* out,uint32_t max);
int32_t ok_cloth_gpu_garment(OkSession* s,int32_t part,uint32_t* out,uint32_t max);
int32_t ok_cloth_gpu_moves(OkSession* s,int32_t part,uint32_t* out_idx,float* out_d,uint32_t max);
/* ok.ClothGpuVerify (diagnosis, default off): with ok_cloth_gpu_set(2) a garment stays the GPU's and the CPU route's moves
   are worked out as well, read here, so the two can be compared vertex by vertex in the one frame. */
void ok_cloth_gpu_verify(int32_t on);
int32_t ok_cloth_gpu_verify_moves(OkSession* s,int32_t part,uint32_t* out_idx,float* out_d,uint32_t max);
/* And the positions those moves are measured from (the garment skinned as the CPU route draws it, before the push and the
   jiggle): the GPU pushes from its own skinned positions, so the moves are comparable only where the baselines agree. */
int32_t ok_cloth_gpu_verify_base(OkSession* s,int32_t part,float* out,uint32_t max);
/* And how often the flip rounds halved each vertex's push: halving is the only `* 0.5` either route does, so a move 2^k
   times the other's means the two counted k different flipped triangles. */
int32_t ok_cloth_gpu_verify_halvings(OkSession* s,int32_t part,uint32_t* out,uint32_t max);
/* And the stage the push works from: how far the cloth's follow and the lift moved each vertex (3 floats each). The two
   routes' skinned positions agree to 0.3 um, so a push that differs must see a different `position + follow + lift`. */
/* out_ran: bit 0 the follow ran this pose, bit 1 the lift did -- a stage that never ran leaves zeroes, which reads
   exactly like "it ran and moved nothing". out_serial: the field this was worked out against, to put beside the one the
   GPU read, so "a frame apart" is read and not guessed. Either may be NULL. */
int32_t ok_cloth_gpu_verify_lift(OkSession* s,int32_t part,float* out_follow,float* out_lift,uint32_t max,uint32_t* out_ran,uint32_t* out_serial);
/* As ok_belly_wrap_deltas, her skin moved by her belly bones, pushed by his penis as BetterPenetration's colliders push
   its belly DynamicBone (belly_bulge::bone_deltas). Same input and output. */
int32_t ok_belly_bone_deltas(OkSession* s,const float* at,float radius,uint32_t* out_idx,float* out_d,uint32_t max);
/* Where the line from her entrance to his glans comes out of her through her back (belly_bulge::back_exit): at as
   ok_belly_wrap_deltas (9 floats); out = the place and her skin's outward normal there (6). 0 found, 1 none, -1 bad input. */
int32_t ok_back_exit(OkSession* s,const float* at,float* out);
/* His penis past her skin folded under it (belly_bulge::clip_deltas): at = where he comes out of her, her skin's outward
   normal there, the way his penis points, how much further under her skin (his skeleton space, metres, 10 floats). Output as ok_belly_wrap_deltas, for his
   penis part (the one with the morph "penis.clip"). */
int32_t ok_penis_clip_deltas(OkSession* s,const float* at,uint32_t* out_idx,float* out_d,uint32_t max);
/* Her hair chains hang under their weight (on 1) or keep the card's own DynamicBone parameters (0). Returns the chains
   changed now, -1 on a bad session. */
int32_t ok_hang_hair(OkSession* s,int32_t on);
/* His penis root turned so his penis points along dir[3] (his skeleton space, Unity): written as his FK on
   cm_J_dan100_00, applied after the pair contacts. 0 ok (out_degrees: turned now), 1 no penis. */
int32_t ok_aim_penis(OkSession* s,const float* dir,float* out_degrees);
/* His penis length (times along his dan bones) and size (his penis root scale), applied from the next frame; 0 ok. */
int32_t ok_set_penis_size(OkSession* s,float length,float scale);
/* For count points (her skeleton space, Unity, 3 each): how far out of her skin near her entrance, metres (below 0 inside,
   1e9 with no skin near), the way out of her there (3) and the nearest skin's distance from her entrance at rest: out[count*5]; 0 ok. */
int32_t ok_skin_check(OkSession* s,const float* at,uint32_t count,float* out);
/* Her tear's way down her face as posed now (her skeleton space, Unity metres): from, down (3 each), step and lift (m);
   up to count points of position + normal (out[count*6]). Returns the number of points, -1 on error. */
int32_t ok_face_tear_path(OkSession* s,const float* from,const float* down,float step,float lift,uint32_t count,float* out);
int32_t ok_static_interaction_frame(OkSession* s,float dt);
int32_t ok_apply_shape_live(OkSession* s,const float* body,int32_t n_body,const float* face,int32_t n_face);
int32_t ok_prepare_shape_live(OkSession* s,const float* body,int32_t n_body,const float* face,int32_t n_face);
int32_t ok_bone_world_matrix(OkSession* s,const char* name,float* out16);
int32_t ok_part_skin_source_hash(OkSession* s,int32_t part,uint8_t* out32);
/* Versioned immutable rig/assignment contract; v1 remains unchanged. */
int32_t ok_part_skin_source_hash_v2(OkSession* s,int32_t part,uint8_t* out32);
int32_t ok_part_raw_morph(OkSession* s,int32_t part,int32_t morph,const char** name,uint32_t* indices,float* deltas,int32_t capacity);
typedef struct OkTextureSettings {
    int32_t filter, wrap_u, wrap_v, srgb, mip_policy;
} OkTextureSettings;
/* Runtime texture creation metadata. 0 success; absent/static property = 1.
   Unity filter 0 Point / 1 Bilinear / 2 Trilinear, wrap 0 Repeat / 1 Clamp.
   mip_policy 1 = encoded-byte RenderTexture mips. Existing view/table ABI unchanged. */
int32_t ok_part_texture_settings(OkSession* s, int32_t part, const char* property, OkTextureSettings* out);
int32_t ok_part_outline_enabled(OkSession* s, int32_t part);
/* Additive APIs; old OkMeshView and binding table layout unchanged.
   value writes four gamma-space components; absent/invalid = 1, untouched.
   PNG pointer borrowed until session close/reload. */
/* Keyword returns 1 enabled, 0 disabled, -1 absent/invalid material. */
/* Complete source metadata JSON; query null/0 then copy, -1 invalid/capacity. */
int32_t ok_part_material_metadata(OkSession* s,int32_t part,uint8_t* out,int32_t cap);
/* An 8-bit RGBA PNG as BGRA8 rows into `out` (`cap` must be width*height*4). 1 decoded; 0 not such a PNG, damaged, or
   another size: decode it another way. No session; any thread. */
int32_t ok_decode_png_bgra(const uint8_t* bytes,int32_t len,uint8_t* out,int32_t cap);
/* Why this part has no material -- ask BEFORE drawing it. 0 nothing said (it has one, or this answer was recorded
   by a build older than 2026-12-17); 1 the renderer lists none; 2 it lists a null reference (0:0); 3 it lists one
   we could not resolve (its dependency bundle is not installed here). 1 and 2 are the asset's author saying "draw
   it with no material", which the original game does, so substituting one there invents a part; 3 is our own gap,
   where a substitute is what keeps a part the original DOES draw visible. All three arrive as material: null, and
   no log line can be consulted from inside the decision that draws it. -1 for an index the session lacks. */
int32_t ok_part_no_material_reason(OkSession* s,int32_t part);
int32_t ok_part_accessory_categories(OkSession* s,const char* card,int32_t outfit,int32_t* out,int32_t capacity);
// Original expression varying: count query with null out; capacity is vertices.
int32_t ok_part_eye_expression_uvs(OkSession* s,int32_t part,float* out,int32_t capacity);
int32_t ok_part_material_keyword(OkSession* s, int32_t part, const char* keyword);
int32_t ok_part_material_value(OkSession* s, int32_t part, const char* property, float* out4);
int32_t ok_part_shader_texture(OkSession* s, int32_t part, const char* property, const uint8_t** out, int32_t* len);

typedef struct OkMeshView {
	const char* role;
	const char* name;
	const float* positions;
	int32_t n_verts;
	const float* normals;
	const uint32_t* indices;
	int32_t n_idx;
	const float* uvs;
	const float* weights;
	const uint16_t* bone_idx;
	const uint8_t* png;
	int32_t png_len;
	const uint8_t* alpha_mask;
	int32_t alpha_mask_len;
	const uint8_t* hair_gloss;
	int32_t hair_gloss_len;
	const uint8_t* detail_mask;
	int32_t detail_mask_len;
	const uint8_t* line_mask;
	int32_t line_mask_len;
	const uint8_t* normal_map;
	int32_t normal_map_len;
	const uint8_t* normal_mask;
	int32_t normal_mask_len;
	const uint8_t* ramp_png;
	int32_t ramp_png_len;
	float shadow_depth;
	float line_width;
	float line_depth;
	float kano_ver_shift;
	const char* blend;
	int32_t unlit;
	const float* uv2;
	const float* uv4;
	const uint8_t* overtex_png;
	int32_t overtex_png_len;
	float overcolor[4];
	float shadow_color[4];
	float line_color[4];
	float shadow_extend;
	float shadow_extend_another;
	float main_tex_st[4];
	float alpha_mask_st[4];
	float normal_map_st[4];
	float normal_mask_st[4];
	float detail_mask_st[4];
	float line_mask_st[4];
	float normal_detail_scale;
	float face_normal;
	float face_shadow;
	float line_tex_on;
	float hair_gloss_st[4];
	float spec_height;
	float specular_power;
	float specular_power_nail;
	float specular_color[4];
	float no_tex_specular;
	float metallic;
	float smoothness;
	int32_t shader_kind;
	const float* rest_positions;
	const char* parent_bone;
	const char* rigid_follow_bone;
	int32_t skel_kind;
	const float* rest_tangents;
	const float* reference_normals;
	const float* uv3;
	const uint8_t* vertex_colors;
	const uint8_t* overtex2_png;
	int32_t overtex2_png_len;
	float overcolor2[4];
	float nip_size;
	float nip_specular;
	float nip_toggle;
	float tex1_mask;
	float texcoord2_st[4];
	float texcoord3_st[4];
	const uint8_t* normal_detail;
	int32_t normal_detail_len;
	float normal_detail_st[4];
	int32_t render_visible; /* Source GameObject visibility, FBS data retained. */
	int32_t item_draw; /* 0=none, 3=Forge main_item, 4=Koikano main_clothes_item. */
	float item_colors[4][4];
	const uint8_t* color_mask;
	int32_t color_mask_len;
	float color_mask_st[4];
	float skin_line_width; /* Koikano/main_skin _LineWidthS, not global _linewidthG. */
	int32_t eye_draw;
	const uint8_t* eye_textures[2];
	int32_t eye_texture_lens[2];
	float eye_colors[2][4];
	float eye_rotations[3];
	float eye_color[4];
	float eye_highlight;
	const float* eye_sample_uvs;
	int32_t draw_layer; /* Draw order among parts drawing the same surface (0 first); see assign_draw_layers. */
} OkMeshView;

typedef struct OkBoneView {
	const char* name;
	int32_t parent;
	float rest_pos[3];
	float rest_rot[4];
	float rest_scl[3];
	float pose_pos[3];
	float pose_rot[4];
	float pose_scl[3];
	int32_t layer;
} OkBoneView;

typedef struct OkMorphView {
	const char* name;
	const uint32_t* indices;
	const float* deltas;
	int32_t n;
} OkMorphView;

typedef struct OkUnrealBindings {
	void (*log)(int32_t level, const char* msg_utf8);
} OkUnrealBindings;

/* Unity local meters/TRS at Animator output, before helpers, ABMX and physics. */
typedef struct OkBodyPose {
	int32_t bone;
	float position[3];
	float rotation[4];
	float scale[3];
} OkBodyPose;

typedef struct OkRustBindings {
	int32_t (*session_open)(
		const char* game_root_utf8,
		const char* card_path_utf8,
		int32_t outfit,
		OkSession** out,
		char* err_buf,
		int32_t err_cap);
	void (*session_free)(OkSession* s);
	int32_t (*part_count)(OkSession* s);
	int32_t (*part_at)(OkSession* s, int32_t i, OkMeshView* out);
	int32_t (*apply_shape)(
		OkSession* s,
		const float* body,
		int32_t n_body,
		const float* face,
		int32_t n_face);
	int32_t (*skin)(OkSession* s);
	int32_t (*shape_body)(OkSession* s, float* out, int32_t cap);
	int32_t (*shape_face)(OkSession* s, float* out, int32_t cap);
	int32_t (*coord_count)(OkSession* s);
	int32_t (*skel_bone_count)(OkSession* s);
	int32_t (*skel_bone_at)(OkSession* s, int32_t i, OkBoneView* out);
	int32_t (*morph_count)(OkSession* s, int32_t part);
	int32_t (*morph_at)(OkSession* s, int32_t part, int32_t morph, OkMorphView* out);
	int32_t (*mouth_pair)(OkSession* s, int32_t part, int32_t pattern, int32_t* close, int32_t* open);
	int32_t (*mouth_pattern_count)(OkSession* s, int32_t part);
	int32_t (*apply_anim_time)(OkSession* s, float t);
	float (*anim_duration)(OkSession* s);
	int32_t (*clip_count)(OkSession* s);
	int32_t (*clip_name)(OkSession* s, int32_t index, char* out, int32_t cap);
	int32_t (*set_anim_clip)(OkSession* s, const char* name_utf8);
	int32_t (*clip_source_count)(OkSession* s);
	int32_t (*clip_source_name)(OkSession* s, int32_t index, char* out, int32_t cap);
	int32_t (*clip_count_for_source)(OkSession* s, const char* source_utf8);
	/* out=NULL, cap=0 queries required UTF-8 bytes including NUL; otherwise 0=success, 1=error. */
	int32_t (*clip_name_for_source)(OkSession* s, const char* source_utf8, int32_t index, char* out, int32_t cap);
	/* 0=source default, 1=Maker, 2=normal, 3=H/esthetic, 4=Studio (ExpressionBone). */
	int32_t (*set_anim_scene_mode)(OkSession* s, int32_t mode);
	/* Sample time may wrap; dt is the actual elapsed frame time, not its difference. */
	int32_t (*apply_anim_frame)(OkSession* s, float t, float dt);
	/* Explicit controller states hold their last frame when this returns zero. */
	int32_t (*anim_looping)(OkSession* s);
	int32_t (*hand_shape_count)(OkSession* s);
	/* KKS ShapeHandInfo: side 0=left/1=right; late rotation override, t clamped. */
	int32_t (*set_hand_shape)(OkSession* s, int32_t side, int32_t enabled, int32_t a, int32_t b, float blend);
	/* Controller 0=Mouth, 1=Eyes, 2=Eyebrow; source target-specific indices. */
	int32_t (*face_pattern_count)(OkSession* s, int32_t part, int32_t control);
	int32_t (*face_pair)(OkSession* s, int32_t part, int32_t control, int32_t pattern, int32_t* close, int32_t* open);
	float (*face_baseline_weight)(OkSession* s, int32_t part, int32_t morph);
	float (*face_default_rate)(OkSession* s, int32_t control);
	float (*face_runtime_setting)(OkSession* s, int32_t setting);
	float (*eye_material_setting)(OkSession* s, int32_t part, int32_t setting);
	int32_t (*set_eye_gaze)(OkSession* s, float left_h, float right_h, float vertical);
	int32_t (*eye_look_pattern_count)(OkSession* s);
	/* Target uses Unity world meters in the actor's local preview space; rates has 3 floats. */
	int32_t (*step_eye_look)(OkSession* s, float x, float y, float z, int32_t pattern, float dt, int32_t enabled, float* rates);
	int32_t (*external_body_pose_at)(OkSession* s, int32_t bone, OkBodyPose* out);
	/* Partial external body pose; missing joints use card-shaped baseline. Invalid frame is atomic. */
	int32_t (*apply_external_body_frame)(OkSession* s, float t, float dt, const OkBodyPose* poses, int32_t count);
	int32_t (*anim_float_count)(OkSession* s);
	/* ranges receives current value, lowest threshold and highest threshold. */
	int32_t (*anim_float_at)(OkSession* s, int32_t index, char* name, int32_t cap, float* ranges);
	int32_t (*set_anim_float)(OkSession* s, const char* name, float value);
	/* Atomic Studio source graph selection. H options are saved Studio values. */
	int32_t (*set_studio_animation)(OkSession* s, const char* key, int32_t is_h, float height, float breast, int32_t is_motion, float motion);
	int32_t (*set_studio_animation_profile)(OkSession* s, const char* key, int32_t is_h, float height, float breast, int32_t is_motion, float motion, const char* yure_source, const char* yure_asset);
	/* 0..3 dynamic enable, 4..12 left shape, 13..21 right shape; -1 invalid. */
	int32_t (*studio_yure_flag)(OkSession* s, int32_t index);
	int32_t (*set_studio_animation_pv_profile)(OkSession* s, const char* key, int32_t is_h, float height, float breast, int32_t is_motion, float motion, const char* yure_source, const char* yure_asset, int32_t pv_mask);
	/* Four serialized slots. FK only controls PV eligibility, not an FK solver. */
	int32_t (*set_studio_pv)(OkSession* s, int32_t mask, int32_t fk);
	int32_t (*studio_pv_flag)(OkSession* s, int32_t index);
	/* Exported shared palette index for the serialized slot; source 0=destination/1=PV. */
	int32_t (*studio_pv_bone)(OkSession* s, int32_t index, int32_t source);
	/* Pins only the limb size corrections' scene; every other per-scene decision (above all
	   whether the ExpressionBone component exists) keeps following the clip. 0 clears the pin,
	   1..=4 = Maker / normal gameplay / H-esthetic / Studio, as set_anim_scene_mode. A host that
	   is itself a character maker screen pins 1 so picking an animation cannot change the card's
	   proportions: KK writes those flags once per screen, not per clip. */
	int32_t (*set_limb_scene_mode)(OkSession* s, int32_t mode);
} OkRustBindings;

int32_t ok_register_bindings(OkUnrealBindings unreal, OkRustBindings* out_rust);

/* The game's OK mod host for hooks that run in ok-extract (src/mod_forward.rs): dispatch takes an okm_dispatch request
   (Tools/ok-mod/host/include/ok_mod_host.h) and returns the answer as UTF-8 released with free, or NULL. Null functions
   clear it. Both are called from any thread. */
typedef const char* (*OkModDispatchFn)(const char* request_json);
typedef void (*OkModFreeFn)(const char* text);
void ok_set_mod_dispatch(OkModDispatchFn dispatch, OkModFreeFn free_text);

/* Per-frame mod calls (src/mod_frame.rs): the mod host's frame function, called from worker threads once per
   character per frame with an OkModFrame (layout in mod_frame.rs); returns bit 0 when it changed bones, and with a
   NULL frame the number of mods taking frames. NULL clears. */
typedef uint32_t (*OkModFrameFn)(void* frame);
void ok_set_mod_frame(OkModFrameFn frame);
/* The mods enabled in this process, one "id@version" per line (src/okmods.rs; the open-cache key hashes them). NULL:
   ask the host through the dispatcher instead. */
void ok_set_enabled_mods(const char* lines);
/* The okMx sections mods make from an original card's KKEx (src/okmods.rs), JSON {mod_id: {version, requires,
   data_b64}}; 0, or the size needed (with NUL) when out is NULL or too small, -1 when the card cannot be read. */
int32_t ok_kkex_mod_sections(const char* card_path, char* out, int32_t cap);
/* Immediate source-authored trigger self re-entry; existing binding table unchanged. */
int32_t ok_animation_trigger_count(OkSession* s);
int32_t ok_animation_trigger_at(OkSession* s, int32_t index, char* name, int32_t cap);
int32_t ok_set_animation_trigger(OkSession* s, const char* name);
int32_t ok_animation_crossfade(OkSession* s, const char* name, float normalized_duration, float normalized_offset);
float ok_animation_elapsed(OkSession* s);
int32_t ok_animation_in_transition(OkSession* s);
/* Base/single child length; returns 0 when no transition or multiple children are active. */
float ok_animation_transition_source_length(OkSession* s);
/* Layer 0 is base. Invalid/inactive indices return 0. Kept outside OkRustBindings. */
int32_t ok_animation_layer_in_transition(OkSession* s, int32_t layer);
float ok_animation_layer_transition_source_length(OkSession* s, int32_t layer);
/* Same-base multi-layer descriptor; changes only the selected independent layer.
   Other child transitions continue. An already transitioning selected layer rejects. */
int32_t ok_animation_crossfade_layer(OkSession* s, int32_t layer, const char* name, float normalized_duration, float normalized_offset);
/* Installed native pairing inventory. Null out/cap0 queries UTF-8 capacity. */
int32_t ok_animation_pair_clip(OkSession* session,const char* key,int32_t layer,char* out,int32_t cap);
int32_t ok_animation_pairs(OkSession* s, char* out, int32_t cap);
int32_t ok_common_animation_pairs(const char* root,char* out,int32_t cap);
/* Builds the per-process memos card opens share for a game folder / OK base library (background, at reader start). 0 = ok. */
int32_t ok_prewarm(const char* root);
/* 1: this thread's opens are background work that yields to foreground opens (fails at a stage boundary while one runs). */
void ok_set_thread_background(int32_t on);
/* The son gate (fileStatus.visibleSonAlways) for this thread's opens: 1 = a Studio add (the man has no son:
   Studio/AddObjectMale.cs:133 with OICharInfo.visibleSon uninitialised), 0 = everywhere else (the default: the card's
   DisplayPenis, KK_UncensorSelector UncensorSelector.cs:468 "InsideStudio ? kept : DisplayPenis"). Only this gate.
   Set it on the thread that calls the open, around that call, and clear it on every way out (pooled threads). */
void ok_open_son_gate_studio(int32_t on);
/* The language this library's on-screen sentences come back in ("zh-TW", "zh-CN", "en"). The caller sets it; this
   library never guesses. 1 = known, 0 = fell back to zh-TW. */
int32_t ok_set_language(const char* lang);
/* Whether opening this OK card (outfit, 9 clothes states or null = all worn) is in the open cache: 1 yes, 0 no, -1 not an OK library card. */
int32_t ok_session_cache_ready(const char* card, int32_t outfit, const uint8_t* clothes);
/* Between scene loads, with no open/prepare job in progress: drop decoded source caches on all workers.
 * Existing sessions keep their owned data. Does not delete disk caches or change library configuration. */
void ok_release_source_caches(void);
int32_t ok_common_animation_pair_clip(const char* root,const char* key,int32_t layer,char* out,int32_t cap);
int32_t ok_select_common_animation(OkSession* s,const char* root,const char* key);
int32_t ok_select_native_preview_animation(OkSession* s,const char* root,const char* key);
/* Two distinct handles, one shared elapsed clock; returns 0 on success. */
/* Optional profiling only. Register once; callback must outlive the module.
   event identifies a fixed native scope; begin is 1, end is 0. */
int32_t ok_set_cpu_trace_callback(void (*callback)(uint32_t event,int32_t begin));
int32_t ok_animation_pair_set_third(OkSession* female,OkSession* third,const char* motion,int32_t swapped);
int32_t ok_animation_pair_frame(OkSession* female, OkSession* male, float time, float dt,
    const char* state, const char* female_motion, const char* male_motion, char* err, int32_t cap);
// 2 = ownership rejected before any solver advancement; 1 = frame failure.
int32_t ok_animation_pair_frame_gpu(OkSession* female,OkSession* male,float time,float dt,
    const char* state,const char* female_motion,const char* male_motion,
    const int32_t* female_parts,const uint64_t* female_revisions,int32_t female_count,
    const int32_t* male_parts,const uint64_t* male_revisions,int32_t male_count,char* err,int32_t cap);
// Callback is borrowed until this blocking call returns; disjoint private parts,
// immutable native arrays, no reentry or retained context on cloneable sessions.
typedef void (*OkPrivateSkinCallback)(void*,int32_t,int32_t,int32_t,const float*,const float*,const float*);
int32_t ok_animation_pair_frame_observed(OkSession* female, OkSession* male,float time,float dt,
    const char* state,const char* female_motion,const char* male_motion,OkPrivateSkinCallback callback,void* context,char* err,int32_t cap);

/* Shared curve/snapshot resources. Null out/cap0 queries byte count. */
int32_t ok_export_shared_clip(const char* root,const char* key,uint8_t* out,int32_t cap);
float ok_shared_clip_duration(const uint8_t* bytes,int32_t len);
/* Same-thread, nestable background preparation scope; releases temporary files on end. */
void ok_begin_animation_preparation(void);
void ok_end_animation_preparation(void);
int32_t ok_session_animation_snapshot(OkSession* s,uint8_t* out,int32_t cap);
OkSession* ok_session_open_animation_snapshot(const uint8_t* bytes,int32_t len);
/* Explicit thread-scoped clothing request; never mutates process environment. */
int32_t ok_session_open_clothes(const char* game,const char* card,int32_t outfit,const uint8_t states[9],OkSession** out,char* err,int32_t cap);
int32_t ok_session_export_shared_clip(OkSession* s,const char* key,uint8_t* out,int32_t cap);
/* Offline deterministic initialization; live install retains private physics. */
int32_t ok_session_prepare_shared_clip(OkSession* s,const uint8_t* bytes,int32_t len);
// GPU rig (gpu_rig/export.rs): the session's body skeleton and palette factorization ("OKGR"), and a shared clip as GPU
// channels ("OKGC"). Size-then-copy: out null and cap 0 answer the size. -1: failed.
int32_t ok_session_gpu_rig(OkSession* s,const uint8_t* clip,int32_t len,uint8_t* out,int32_t cap);
int32_t ok_session_gpu_clip(OkSession* s,const uint8_t* clip,int32_t len,uint8_t* out,int32_t cap);
// The installed clip's pose at t without the frame's dynamics (a native-only pose bank). 0: done.
int32_t ok_session_sample_frame(OkSession* s,float t);
// How fast her walk clip carries her, m/s (gpu_rig/walk.rs: the planted foot in her root space, the mean over the clip);
// < 0: unknown. Leaves the clip installed and posed at its start.
float ok_session_walk_speed(OkSession* s,const uint8_t* clip,int32_t len);
// Her walk through the clip, one frame per 1/60 s from its start, three floats a frame into out (at most cap floats):
// speed m/s, the planted foot's ball x and z (root space, metres). The frame count, or -1. Leaves the clip posed at its start.
int32_t ok_session_walk_curve(OkSession* s,const uint8_t* clip,int32_t len,float* out,int32_t cap);
int32_t ok_session_apply_contact_frame(OkSession* s,float t,float dt,const uint8_t* json,int32_t len);
int32_t ok_session_install_shared_clip(OkSession* s,const uint8_t* bytes,int32_t len);
/* Game sessions: play OKCLIP01 bytes keeping the session's game root. */
int32_t ok_session_install_video_clip(OkSession* s,const uint8_t* bytes,int32_t len);
/* Her posed colliders as JSON, for a read-only overlay: per collider the authored fields and the capsule the
   solver collides against (a, b, draw_radius, sphere) in her Unity space, plus counts for all four groups
   (native, ordinary_other, ordinary_bottom, breast -- the group is who sees the collider, not where on the
   body it sits) and native_declared. out NULL with cap 0 gives the length needed. */
int32_t ok_session_body_colliders(OkSession* s,uint8_t* out,int32_t cap);
/* Immutable catalogue preparation, safe without a live session on a worker. */
int32_t ok_session_animation_names(OkSession* s,const char* source,int32_t sources,uint8_t* out,int32_t cap);
int32_t ok_animation_source_labels(const char* root,const char* source,uint8_t* out,int32_t cap);
int32_t ok_prepare_studio_animation(const char* root,const char* key,const char* source,const char* owner);
int32_t ok_prepare_animation_source(const char* root,const char* source);
int32_t ok_prepare_animation_clip(const char* root,const char* key);
int32_t ok_prepare_animation_pair(const char* root,const char* state,const char* female_motion,const char* male_motion);
int32_t ok_animation_has_clip(OkSession* s,const char* key);
/* Copy validated prepared clothing variants when saving an embedded card. */
int32_t ok_copy_portable_clothing_states(const char* source,const char* output,char* err,int32_t cap);
/* Low-poly companion of an exported card (instant-meshes remesh, shared rig,
   binary glTF). Capture on the game thread; export may run on a worker and
   writes <card>.lowpoly.glb and <card>.lowpoly.json. budget<=0: default. */
void* ok_lowpoly_capture(OkSession* s,char* err,int32_t cap);
int32_t ok_lowpoly_export(const void* source,const char* card,int32_t budget,char* summary,int32_t summary_cap,char* err,int32_t cap);
void ok_lowpoly_free(void* source);
int32_t ok_editor_body_physics(OkSession* session,float softness,float weight);
/* How the bust (part 0) or the hips (part 1) move for every character: mode 0 the original verlet, 1 pudding,
 * 2 (hips) the prefab's own values; softness < 0 the card's (bust) or the default (hips). Built in on the next
 * ok_session_refresh_body_physics, load or shape change. 0 on success. */
int32_t ok_set_body_part_physics(int32_t part,int32_t mode,float softness);
int32_t ok_session_refresh_body_physics(OkSession* session);
/* Her dynamics (accessory/hair chains, clothes chains, body) back to rest, built again on the next step: a replay
 * from a known start reaches the same pose at the same time (ok.Anim.SetTime). 0 on success. */
int32_t ok_session_reset_dynamics(OkSession* session);
/* ChaControl.playDynamicBoneBust: body dynamics of kind (0 bust L, 1 bust R, 2 hip L, 3 hip R) on or held still. 0 ok. */
int32_t ok_session_set_body_dynamic_enabled(OkSession* session, int32_t kind, int32_t enabled);
/* Her dynamic chains as read: owner, component, root, parameters and colliders, JSON. Size with a null out. */
int32_t ok_session_dynamic_chains_json(OkSession* session, uint8_t* out, int32_t cap);
/* Accessories hung on another accessory's bone (okAp): rows read for this outfit, how many got the parent's
 * solved attach point, and the entries. JSON. Size with a null out. */
/* Apply the okAp attach points at rest (no animation playing). Returns the number of
   parts that now carry an external parent, or -1 for an invalid session. */
int32_t ok_session_apply_acc_parents_at_rest(OkSession* session);
/* 刚性子换父的 neutral：旧父的世界矩阵（row-major 16 floats）。0 = 这根骨不是换父来的。 */
int32_t ok_session_rigid_reparent_neutral(OkSession* session, const char* follow_bone, float* out16);
int32_t ok_session_acc_parents_json(OkSession* session, uint8_t* out, int32_t cap);
/* Her skin where he lifts it cut finer, one-on-one only: once, after opening, before the mesh is built. The vertices
 * added, -1 without a session. */
int32_t ok_session_refine_belly(OkSession* session);
/* The eyes past the source's limits for every character (on by default): the look follows past the pattern's
 * angles and the iris moves on in proportion, up to most (in rates, 1 the source's limit); 0 keeps the limits. */
int32_t ok_set_eye_look_unlimited(int32_t enabled,float most);
int32_t ok_editor_decode_mods(const uint8_t* data,int32_t len,uint8_t* out,int32_t cap);
int32_t ok_editor_encode_mods(const uint8_t* data,int32_t len,const char* json,uint8_t* out,int32_t cap);
int32_t ok_editor_apply_mods(OkSession* session,const char* json,int32_t coordinate);
/* A style's bone modifiers on top of the card's (JSON list of bones; empty gives the card's back), from the next shape or pose on. */
int32_t ok_set_style_bones(OkSession* session,const char* json);
/* ok_editor_apply_mods, then the card's sliders (null/0 = the session's), building the shape once when possible. */
int32_t ok_editor_apply_mods_shape(OkSession* session,const char* json,int32_t coordinate,const float* body,int32_t n_body,const float* face,int32_t n_face);

/* PhysX DynamicBone back end (OKPhysXSecondary). Registers the chain solver for
   this module's copy of the library; null pointers restore the built-in solver.
   solve takes const OkPxChainStep* (see OKPhysXSecondary/OKPhysXSecondaryAbi.h). */
void ok_set_physx_dynamic_solver(int32_t (*solve)(const void* step), void (*release)(uint64_t key),
	void (*publish_body)(uint64_t group, const void* capsules, uint32_t count),
	int32_t (*ragdoll)(uint64_t group, void* bones, uint32_t count, float dt),
	float (*head_tilt)(void),
	int32_t (*solve_batch)(uint64_t batch, void* steps, uint32_t count),
	int32_t (*audit)(void));
/* Weight (1..10) and hardness (1..10) of hair/cloth/accessory chains for the built-in Verlet of the one-to-one
   characters, read through get on every step (OKPhysXSecondary.Weight / Hardness). Null: as authored. */
void ok_set_secondary_tuning_source(void (*get)(float* weight, float* hardness));


/* ---- OK animation (skeleton-agnostic animation, groups, blend spaces; src/okanim) ---- */
typedef struct OkAnimPlayer OkAnimPlayer;
int32_t ok_okanim_last_error(char* out, int32_t cap);
int32_t ok_okanim_from_clip(OkSession* s, const char* key, float fps, uint8_t* out, int32_t cap);
int32_t ok_okanim_from_vmd(const OkSession* s, const char* vmd_path, const char* params_json, uint8_t* out, int32_t cap);
/* The same solve for a worker thread: new copies the character's rig out of the session on the session's thread (s may
   be null), run solves on the first call and keeps the bytes (null out/cap0 queries the size; errors through
   ok_okanim_last_error on that thread), free releases it. */
typedef struct OkVmdJob OkVmdJob;
OkVmdJob* ok_okanim_vmd_job_new(const OkSession* s, float obj_scale_y);
int32_t ok_okanim_vmd_job_run(OkVmdJob* j, const char* vmd_path, const char* params_json, uint8_t* out, int32_t cap);
void ok_okanim_vmd_job_free(OkVmdJob* j);
/* A camera VMD's keys as a JSON array (time, world_pos, rot, fov...). Null out/cap0 queries the size. */
int32_t ok_mmdd_camera_from_vmd(const char* vmd_path, uint8_t* out, int32_t cap);
int32_t ok_okanim_session_rest(OkSession* s, uint8_t* out, int32_t cap);
int32_t ok_okanim_quality(const uint8_t* bytes, int32_t len, const char* header, uint8_t* out, int32_t cap);
int32_t ok_okanim_set_posture(int32_t on);
int32_t ok_okanim_profile(int32_t reset, uint8_t* out, int32_t cap);
int32_t ok_okanim_set_parallel_finish(int32_t on);
int32_t ok_player_set_walk(OkAnimPlayer* p, const uint8_t* bytes, int32_t len);
int32_t ok_okanim_modify(const uint8_t* bytes, int32_t len, const char* op, const char* header, uint8_t* out, int32_t cap);
typedef struct OkAnimBatch OkAnimBatch;
OkAnimBatch* ok_okanim_batch_start(OkSession* s, const char* items_json, float fps, int32_t threads);
int32_t ok_okanim_batch_poll(const OkAnimBatch* b, int32_t from, uint8_t* out, int32_t cap);
void ok_okanim_batch_cancel(const OkAnimBatch* b);
void ok_okanim_batch_free(OkAnimBatch* b);
int32_t ok_session_dynamic_bones(OkSession* s, uint8_t* out, int32_t cap);
/* Pose recorder (OK Studio timeline -> .okanim): frame() records the session's current body pose; finish() returns the OKANIM bytes (out null / cap 0: size). */
typedef struct OkPoseRecorder OkPoseRecorder;
OkPoseRecorder* ok_okanim_record_start(OkSession* s);
int32_t ok_okanim_record_frame(OkPoseRecorder* r, OkSession* s);
int32_t ok_okanim_record_finish(OkPoseRecorder* r, float fps, int32_t looping, const char* name, uint8_t* out, int32_t cap);
void ok_okanim_record_free(OkPoseRecorder* r);
int32_t ok_okanim_from_locals(const char* header_json, const float* rotations, int32_t rotation_count, const float* hips, int32_t hips_count, uint8_t* out, int32_t cap);
int32_t ok_okanim_info(const uint8_t* bytes, int32_t len, uint8_t* out, int32_t cap);
int32_t ok_okanim_get_tracks(const uint8_t* bytes, int32_t len, float* out, int32_t cap);
int32_t ok_okanim_set_tracks(const uint8_t* bytes, int32_t len, const float* data, int32_t count, uint8_t* out, int32_t cap);
int32_t ok_okanim_target_rest(const char* target_json, float* out, int32_t cap);
int32_t ok_okanim_edit(const uint8_t* bytes, int32_t len, const char* patch_json, uint8_t* out, int32_t cap);
int32_t ok_okanim_sample_onto(const uint8_t* bytes, int32_t len, const char* target_json, float t, float* out, int32_t cap);
int32_t ok_okgroup_from_pair(OkSession* female, OkSession* male, const char* state, const char* female_motion, const char* male_motion, float fps, uint8_t* out, int32_t cap);
OkAnimPlayer* ok_player_create(const char* spec_json, const uint8_t* const* blobs, const int32_t* lengths, int32_t count);
void ok_player_free(OkAnimPlayer* p);
int32_t ok_player_set_param(OkAnimPlayer* p, int32_t index, float value);
float ok_player_duration(const OkAnimPlayer* p);
int32_t ok_player_roles(const OkAnimPlayer* p);
int32_t ok_player_sample_onto(const OkAnimPlayer* p, int32_t role, const char* target_json, float t, float* out, int32_t cap);
int32_t ok_player_root_drift(const OkAnimPlayer* p, int32_t role, float t, float* out);
int32_t ok_player_set_aliases(OkAnimPlayer* p, const char* json);
int32_t ok_player_curves(const OkAnimPlayer* p, int32_t role, float t, uint8_t* out, int32_t cap);
int32_t ok_player_apply(OkAnimPlayer* p, OkSession* const* sessions, int32_t count, float t, float dt, uint8_t* report, int32_t cap);

/* OK base library models (.okmodel): editor preview and edits.
   Text/PNG getters return the byte length (call again with a buffer that large); -1 on error. */
int32_t ok_okmodel_info(const char* library, const char* id_hex, uint8_t* out, int32_t cap);
int32_t ok_okmodel_open_session(const char* library, const char* id_hex, const char* prefab, int32_t include_disabled, OkSession** out, char* err, int32_t cap);
/* A prefab with an Animator of its own (the H caress items): its skinned meshes and transform tree from a library model.
   Draw it with ok_okmodel_open_session of the same prefab; ok_skinned_item_pose_session poses it at t seconds into a state
   of anim_root (values_json {"parameter": value}, nullable) and writes its vertices into that session's parts of the same
   names (returns the parts written, -1 on error). ok_controller_layer_state: the state of controller `owner` in a states:
   source on override layer `layer` (> 0) or its base state (<= 0), as "source|label"; byte length, -1 none. */
typedef struct SkinnedItem OkSkinnedItem;
int32_t ok_skinned_item_open(const char* library, const char* id_hex, const char* prefab, OkSkinnedItem** out, char* err, int32_t cap);
void ok_skinned_item_close(OkSkinnedItem* item);
int32_t ok_skinned_item_pose_session(OkSkinnedItem* item, OkSession* session, const char* anim_root, const char* state, float t, const char* values_json);
int32_t ok_controller_layer_state(const char* anim_root, const char* source, const char* owner, int32_t layer, uint8_t* out, int32_t cap);
/* key with the controller's override layer `layer` switched on (on != 0) or off, as a playable key; byte length, -1 none. */
int32_t ok_key_with_layer(const char* anim_root, const char* key, int32_t layer, int32_t on, uint8_t* out, int32_t cap);
/* A card's skin colour (skinMainColor, sRGB RGBA) into out[4]: 0, or -1 (no card). */
int32_t ok_card_skin_color(const char* card, float* out);
/* Studio item FK: fk_json = [[bone, [x, y, z]], ...] (local Unity Euler degrees) turned before the meshes are baked. */
/* OK Studio character state: status_json = {"tears_lv","hoho_aka_rate","nip_stand_rate","skin_tuya_rate","siru_lv":[5],"show_accessory":[21] (20 slots + one for every MoreAccessories slot)} (each optional); states nullable (clothes as ok_session_open_clothes). */
int32_t ok_session_open_status(const char* game_root, const char* card, int32_t outfit, const uint8_t* states, const char* status_json, OkSession** out, char* err, int32_t cap);
/* Studio item patterns (character list mt_pattern) of the OK base library: JSON [[id, name], ...]; a pattern's mask PNG (-1: none). out null / cap 0: size. */
int32_t ok_studio_patterns(const char* library, uint8_t* out, int32_t cap);
int32_t ok_studio_pattern_png(const char* library, int32_t id, uint8_t* out, int32_t cap);
/* PNG of texture `name` in game bundle `bundle` (e.g. a Studio filter LUT from studio_items.json "filters"); -1: none. */
int32_t ok_studio_texture_png(const char* library, const char* bundle, const char* name, uint8_t* out, int32_t cap);
/* Eye set of eyes pattern `ptn` (character list cha_eyeset) as JSON: eyes_ptn (blend shape pattern), eye_base, hitomi,
 * gag (1..3), textures, changes_parts. Byte count (copied when it fits `cap`); -1: none. */
int32_t ok_eye_set_json(const char* library, int32_t ptn, uint8_t* out, int32_t cap);
/* Prefab-space transform of a node (Unity position m, quaternion xyzw, scale) into out[10]; 0 found, 1 not. */
int32_t ok_okmodel_node_world(const char* library, const char* id, const char* prefab, const char* node, float* out);
int32_t ok_okmodel_open_session_fk(const char* library, const char* id_hex, const char* prefab, int32_t include_disabled, const char* fk_json, OkSession** out, char* err, int32_t cap);
/* Bones the prefab's skinned meshes follow (item FK): JSON array of names; returns the byte length (larger than cap: nothing written). */
int32_t ok_okmodel_fk_bones(const char* library, const char* id_hex, const char* prefab, uint8_t* out, int32_t cap);
/* Render-to-texture cameras of a prefab (a Studio camera item): JSON array of {key, target, width, height, pos[3],
 * rot[4] (prefab space, Unity m / xyzw), fov, near, far, orthographic, ortho_size, clear_flags, background[4]}; returns
 * the byte length (larger than cap: nothing written). */
int32_t ok_okmodel_render_cameras(const char* library, const char* id_hex, const char* prefab, uint8_t* out, int32_t cap);
/* Realtime lights of a prefab (a Studio map's lamps: not baked, not its SunLightInfo sun): JSON array of {node, name, kind
 * (0 spot, 1 directional, 2 point), pos[3], rot[4] (Unity prefab space), color[4], intensity, range, spot_angle, culling_mask,
 * shadows, lightmapping, times (time-of-day mask, 0: always), cookie, cookie_map (its texture recorded), cookie_size (Unity m),
 * cookie_clamp}; out null / cap 0: size. */
int32_t ok_okmodel_map_lights(const char* library, const char* id_hex, const char* prefab, uint8_t* out, int32_t cap);
/* PNG of a map lamp's cookie (the lamp's `node` in ok_okmodel_map_lights). Returns the length (larger than cap: nothing
 * written); -1 when the lamp has no recorded cookie. */
/* 1 when a map prefab's times are a KK-era map's (day, evening, night as 0, 1, 2), which OK numbers one higher; 0 when
 * not; -1 on error. */
int32_t ok_okmodel_sun_times_shifted(const char* library, const char* id_hex, const char* prefab);
int32_t ok_okmodel_map_light_cookie(const char* library, const char* id_hex, const char* prefab, int32_t node, uint8_t* out, int32_t cap);
int32_t ok_okmodel_edits_get(const char* library, const char* id_hex, uint8_t* out, int32_t cap);
int32_t ok_okmodel_edits_set(const char* library, const char* id_hex, const char* json, char* err, int32_t cap);
int32_t ok_okmodel_first_prefab(const char* library, const char* id_hex, char* out, int32_t cap);
int32_t ok_okmodel_save_as(const char* library, const char* id_hex, char* out, int32_t cap);
int32_t ok_okmodel_texture_png(const char* library, const char* id_hex, const char* name, uint8_t* out, int32_t cap);

/* 1 when the session reads the game installation, 0 when it is self-contained (portable pack, OK base library). */
int32_t ok_session_has_game_root(OkSession* s);
int32_t ok_session_set_blush(OkSession* s, float rate);
/* The face composite kept for live makeup edits (live_face.rs). A handle is an ok_session_live_face result; draw and set
 * may be called from different threads. */
void ok_live_face_keep(int32_t on);
void* ok_session_live_face(const OkSession* s);
void ok_live_face_free(void* face);
int32_t ok_live_face_set(const void* face, const char* key, float value);
int32_t ok_live_face_size(const void* face);
/* `png`: 0 pixels, 1 a PNG, 2 pixels of a large thin part made small (1 is returned: draw it again with 0). */
int32_t ok_live_face_draw(const void* face, int32_t part, int32_t png, void (*take)(void* user, const uint8_t* bytes, int64_t length, int32_t width, int32_t height), void* user);
int32_t ok_live_face_part(const void* face, int32_t i, int32_t* texture);
int32_t ok_live_face_material(const void* face, int32_t i, int32_t value, char* name, float* out4);
int32_t ok_live_face_keeping(void);
int32_t ok_live_face_moved(const void* face, int32_t part);
int32_t ok_session_place_live_eyes(OkSession* s, const void* face);
// A face or body setting without the model loaded again (looks.rs): the card's head and body opened alone; what of them
// `live` draws differently (`now` keeps only those parts, indices[k] the live index of its part k; -1: to be loaded);
// their looks taken over into `live`.
int32_t ok_session_open_looks(const char* game, const char* card, int32_t outfit, const uint8_t* states, int32_t scope, OkSession** out, char* err, int32_t err_cap);
int32_t ok_session_look_changes(const OkSession* live, OkSession* now, int32_t scope, int32_t* indices, int32_t capacity, char* err, int32_t err_cap);
void ok_session_take_looks(OkSession* live, const OkSession* now, const int32_t* indices, int32_t count);
// Another head on the character on screen: whether only it differs (0), `now` cut down to it (any thread), put on her (its
// parts come last; gone[]: the numbers of those that are no more, their count returned, -1 not possible). Or a material copied on her body or taken
// off it; 1: the same, and her other looks are to be asked for once more after it.
int32_t ok_session_head_fits(const OkSession* live, OkSession* now, int32_t face_only, char* err, int32_t err_cap);
int32_t ok_session_head_keep(OkSession* now, char* err, int32_t err_cap);
// The parts of her face and body drawn with the material Material Editor calls `name` (live_material.rs); how many there are.
int32_t ok_session_live_material_parts(const OkSession* s, const char* name, int32_t* out, int32_t cap);
// 1: the colour of head part `part` is laid into its texture, its material's `_Color` is white: a new one waits for an open.
int32_t ok_session_live_colour_in_picture(const OkSession* s, int32_t part);
// Those drawn by the renderer it calls `name`; and a part's normals recalculated (Material Editor's renderer property 3) as moves
// of the mesh it was built with, 3 floats a vertex: worked out (`now` null), or as part `at` of `now` has them. The vertices; 0: another mesh.
int32_t ok_session_live_renderer_parts(const OkSession* s, const char* name, int32_t* out, int32_t cap);
int32_t ok_session_live_normals(const OkSession* live, int32_t part, const OkSession* now, int32_t at, float* out, int32_t cap);
int32_t ok_session_head_take(OkSession* live, OkSession* now, int32_t* gone, int32_t capacity, char* err, int32_t err_cap);
int32_t ok_session_store_live_face(OkSession* s, const void* face, int32_t part, const uint8_t* png, int64_t length);
/* The body page's live edits (src/live_body.rs, Docs/READER_LIVE_EDIT_BODY.md). A live body is freed by its taker and may be
 * drawn on any thread; ok_live_body_set answers bit 0 texture, bit 1 values, bit 2 bones, 0 nothing to see, -1 not live. */
void ok_live_body_keep(int32_t on);
void* ok_session_live_body(const OkSession* s);
void ok_live_body_free(void* body);
int32_t ok_live_body_set(const void* body, const char* key, float value);
int32_t ok_live_body_textures(const void* body);
int32_t ok_live_body_draw(const void* body, int32_t texture, int32_t png,
    void (*take)(void* user, const uint8_t* bytes, int64_t length, int32_t width, int32_t height), void* user);
int32_t ok_live_body_part(const void* body, int32_t i, int32_t* texture);
/* Her hair's colours shown without an open (live_hair.rs). _set: count keys hair.parts.<slot>.<baseColor|startColor|endColor|
   outlineColor|glossColor>.<channel>, 0, or -1 with nothing changed (err: why). _value: material colour i of a session part that
   is a colour of her hair, 1 or 0 past the last (name 32 bytes, value 4 floats). _texture: a part's texture that has the colours
   in it (null: none), drawn on any thread with ok_live_hair_draw (PNG), freed with ok_live_hair_free. ok_session_store_live_hair:
   the session keeps the values (png null) or the drawn texture of a part. ok_live_colour_shift: the HSV value moved by by. */
int32_t ok_session_live_hair_set(const OkSession* s, const char* const* keys, const float* values, int32_t count, char* err, int32_t cap);
void ok_session_live_hair_undo(const OkSession* s);	/* the last _set, before anything was shown of it */
int32_t ok_session_live_hair_value(const OkSession* s, int32_t part, int32_t i, char* name, float* value);
void* ok_session_live_hair_texture(const OkSession* s, int32_t part);
int32_t ok_live_hair_draw(const void* texture, void (*take)(void* user, const uint8_t* bytes, int64_t length), void* user);
void ok_live_hair_free(void* texture);
void ok_session_store_live_hair(OkSession* s, int32_t part, const uint8_t* png, int64_t length);
void ok_live_colour_shift(double* rgb, double by);
/* The session part of garment i that is drawn with the body's own material (as part 0 of the above); -1 past the last.
   Changes with her clothes. */
int32_t ok_session_live_body_copy(const OkSession* s, int32_t i);
int32_t ok_live_body_material(const void* body, int32_t part, int32_t i, char* name, float* value);
int32_t ok_session_store_live_body(OkSession* s, const void* body, int32_t texture, const uint8_t* png, int64_t length);
int32_t ok_session_live_type_bone(OkSession* s, const void* body);
/* Another kind of the body page (appearance/live_body_kind.rs). read: worker (wait 1) or, for one read already, anywhere
   (wait 0); null: the card has to be opened to see it. pick: -1 the same, else bits as set, 8 nipples, 16 under-hair,
   32 detail, 64 detail mask. over: picture `at` (0 to 3 of those) of live part `part`: 1 and its PNG, 0 none, -1 not picked. */
void* ok_live_body_kind_read(const void* body, const char* root, const char* opened, const char* cache, const char* target, const char* key, int32_t wait, char* err, int32_t cap);
void ok_live_body_kind_free(void* kind);
int32_t ok_live_body_pick(const void* body, const void* kind);
int32_t ok_live_body_value(const void* body, const char* key, float* out);
int32_t ok_live_body_over(const void* body, int32_t part, int32_t at, int32_t* settings5,
    void (*take)(void* user, const uint8_t* bytes, int64_t length, int32_t width, int32_t height), void* user);
/* Another kind of makeup (appearance/live_kind.rs). read: worker (wait 1) or, for one read already, anywhere (wait 0); null:
   the card has to be opened to see it. pick: -1 the same, else bits as set, 16 lip, 32 eyeshadow, 64 thin parts. */
void* ok_live_kind_read(const void* face, const char* root, const char* opened, const char* cache, const char* target, const char* key, int32_t wait, char* err, int32_t cap);
void ok_live_kind_free(void* kind);
int64_t ok_live_kind_bytes(const void* kind);
int64_t ok_live_body_kind_bytes(const void* kind);
void ok_live_kind_budget(int64_t bytes);
int32_t ok_live_face_alpha(const void* face, int32_t i);
int32_t ok_live_face_pick(const void* face, const void* kind);
int32_t ok_live_face_value(const void* face, const char* key, float* out);
/* The texture parameters of her head's materials that are others since the open (live_face.rs): _slot: name (32 bytes), whether it
   moved since last asked, the number of parts (-1 past the last); _slot_part: the kth's session part; _over: its texture.
   _sampling: 1 and part i's (-1: the composite's) when it is not the opened texture's, 2 and the opened one's, 0 no such part.
   _covered: 1 when picking target needs _bare first (null: any); _bare: a worker reads her head without Material Editor's
   textures, 0 or -1 and why. _copy_eye: one pupil to the other, answers as _pick. */
int32_t ok_live_face_slot(const void* face, int32_t at, char* name32, int32_t* moved);
int32_t ok_live_face_slot_part(const void* face, int32_t at, int32_t k);
int32_t ok_live_face_sampling(const void* face, int32_t i, int32_t* settings5);
int32_t ok_live_face_covered(const void* face, const char* target);
int32_t ok_live_face_bare(const void* face, const char* root, const char* cache, const char* card, int32_t outfit, char* err, int32_t cap);
int32_t ok_live_face_copy_eye(const void* face, int32_t from);
int32_t ok_session_show_double_teeth(OkSession* s, int32_t on);
int32_t ok_live_face_over(const void* face, int32_t at, int32_t* settings5, void (*take)(void* user, const uint8_t* bytes, int64_t length, int32_t width, int32_t height), void* user);
int32_t ok_session_set_iris_small(OkSession* s, float rate);
int32_t ok_session_set_pupil_scale(OkSession* s, float scale);
int32_t ok_session_set_pupil_offset(OkSession* s, float x, float y);
int32_t ok_session_set_pupil_stretch(OkSession* s, float across, float down);
int32_t ok_iris_recolor(uint8_t* pixels, int32_t width, int32_t height, float hue, float saturation, float value);
int32_t ok_iris_mark(uint8_t* pixels, int32_t width, int32_t height, int32_t shape, float across, float down, float opacity, float hue, float saturation, float value);
int32_t ok_iris_without_highlights(uint8_t* pixels, int32_t width, int32_t height);
/* Size-then-copy (`out == NULL || cap <= 0` returns required bytes incl. NUL; `-1` on error). `target_dic_key < 0` parses full-scene XML. */
int32_t ok_studio_timeline_read_xml(const char* path_or_xml, int32_t is_path, int32_t target_dic_key, char* out, int32_t cap);
int32_t ok_studio_timeline_write_xml(const char* path, const char* json, int32_t single_file, char* err, int32_t cap);
/* Size-then-copy (`out == NULL || cap <= 0` returns required bytes incl. NUL; `-1` on error). */
int32_t ok_studio_vnge_pose_read(const char* path, char* out, int32_t cap);
int32_t ok_studio_vnge_pose_write(const char* path, const char* category, const char* json, const uint8_t* png_bytes, int32_t png_len, char* err, int32_t cap);

/* Rebuild <library>/mods_index.db from <mods_dir> in this process (a mod installed while the reader runs).
   Size-then-copy as ok_library_mod_guids; always JSON, so a failure carries its reason:
   {"archives":N,"guid_rows":G,"override_rows":O,"millis":T} or {"error":"..."}. Slow; never on the game thread,
   and never while a card open holds the database open (Windows refuses to replace it then). */
int32_t ok_mods_reindex(const char* library, const char* mods_dir, char* out, int32_t cap);
/* When that index was built (meta.built_at_unix, seconds); 0 when it does not say, -1 when there is no database. */
int64_t ok_mods_index_built_at(const char* library);

/* ---- Squeeze: her soft tissue pressed by rigid colliders (Docs/SOFT_BODY_SQUEEZE_PLAN.md) ---- */

/* The regions her body is cut into at open, from its bone weights. Phase 1 solves 0 and 1 only. */
enum { OK_SQUEEZE_BUST_L=0, OK_SQUEEZE_BUST_R=1, OK_SQUEEZE_HIP_L=2, OK_SQUEEZE_HIP_R=3,
       OK_SQUEEZE_BELLY=4, OK_SQUEEZE_THIGH_L=5, OK_SQUEEZE_THIGH_R=6, OK_SQUEEZE_REGIONS=8 };

/* One rigid collider, kinematic: where the caller says it is, this frame. Her skeleton space, Unity metres.
   kind 1, a rounded box: half = its half extents along its own x, y, z (its faces before rounding), radius the rounding
   of its edges and corners (0 sharp). kind 2, a capsule: its segment runs along its own y, half[1] its half length,
   radius its radius; half[0], half[2] unused. kind 0: skipped. */
typedef struct OkSqueezeCollider {
    int32_t kind;
    int32_t id;          /* the caller's own tag */
    float   center[3];
    float   rot[4];      /* unit quaternion x, y, z, w: its own axes in her skeleton space */
    float   half[3];
    float   radius;
} OkSqueezeCollider;     /* 52 bytes, no padding */

/* volume_keep: the share of the dented volume that bulges out round the contact, 0..1 (0.9 when out of range).
   softness: below 0, read off her card (bust softness, as ok_editor_body_physics sets it live); else 0..1.5.
   friction: how far her skin goes along with a collider sliding on it, 0..1: a held vertex is taken up to
   friction x its depth under the collider, past that the collider slides on. 0 (and below) none. */
typedef struct OkSqueezeParams {
    float volume_keep;
    float softness;
    float friction;
    float softness_scale; /* times her softness, the card's or the one given: 0.25..3; 0 means 1 */
    float press_tau_s;    /* seconds her skin takes to give way (time constant): 0 means 0.03; below 0 no lag, the press is drawn at once */
    float release_tau_s;  /* seconds to come back: 0 means 0.03 + 0.02 x her softness */
    float creep;          /* how much of a long press stays a while after it lets go, 0..0.5: 0 means 0.15, below 0 none */
    float cloth;          /* her clothes over her pressed skin go along with it: 0 and above yes, below 0 no */
} OkSqueezeParams;       /* 32 bytes */

/* What the last ok_squeeze_solve did. Lengths in metres, volumes in cubic metres, times in milliseconds. */
typedef struct OkSqueezeStats {
    uint32_t struct_size;            /* in: sizeof(OkSqueezeStats) of the caller; out: bytes written */
    int32_t  body_part;              /* her body's session part index, -1 none */
    uint32_t body_verts;             /* vertices of that part */
    uint32_t colliders;              /* colliders set (kind != 0) */
    uint32_t solves;                 /* ok_squeeze_solve calls that ran the solver, since open */
    uint32_t revision;               /* goes up each time the moves handed out differ from the last ones */
    uint32_t contact_verts;          /* skin vertices held on a collider's surface */
    uint32_t moved_verts;            /* vertices in the moves handed out (each moved 50 micrometres or more) */
    uint32_t region_verts[8];        /* vertices of each region (OK_SQUEEZE_*), 0 a region she has none of */
    uint32_t region_moved[8];        /* of moved_verts, by region */
    float    max_depth_m;            /* how deep the colliders reach under her posed skin before the solve */
    float    max_move_m;             /* the longest move handed out */
    float    residual_depth_m;       /* how deep they still reach after it (over cap_m only) */
    float    cap_m;                  /* the thickest flesh of the regions in contact: no move is longer */
    float    dent_volume_m3;         /* volume pressed in */
    float    bulge_volume_m3;        /* volume pushed out round it */
    float    region_volume_m3[8];    /* each region's volume now (cones from its anchor to its triangles) */
    float    region_rest_m3[8];      /* the same with no moves, this pose */
    float    prepare_ms;             /* cutting the regions, once per body */
    float    solve_ms;               /* the last solve */
    float    softness;               /* the softness it used: the card's or the one given, times softness_scale; 0..1.5 */
    float    filtered_move_m;        /* the largest move handed out: what is drawn, behind max_move_m by the lag. moved_verts counts these */
    float    creep_charge;           /* how much of a long press has built up, 0..1 */
    float    tangent_mean_m;         /* how far the held skin is dragged along with a sliding collider: the mean over contact_verts */
    float    tangent_max_m;          /* and the most */
    uint32_t slipping_verts;         /* held vertices dragged as far as the friction holds, the collider sliding on over them */
    uint32_t cloth_parts;            /* her garments lying over her pressed skin, on her body skeleton or with a rig of their own (looked at when she is first pressed) */
    uint32_t cloth_moved_verts;      /* their vertices moved with her skin now (ok_squeeze_cloth hands them out) */
    uint32_t cloth_unfollowed_parts; /* her garments with a rig of their own not yet looked at (their solve has not run since she was pressed) */
    uint32_t cloth_poke_verts;       /* skin vertices the press put through the cloth tied to them: 0.5 mm further out past it than unpressed. To be 0 */
    uint32_t cloth_poke_rest;        /* skin vertices past the cloth tied to them with nothing pressed, a plain count (hundreds on a dressed card: not a fault) */
    float    cloth_ms;               /* the clothes' share of solve_ms */
} OkSqueezeStats;

/* Her colliders from now on: replaces the whole list (copied; n 0 none), params NULL the defaults. Returns n, -1 bad input. */
int32_t ok_squeeze_set(OkSession* s,const OkSqueezeCollider* colliders,uint32_t n,const OkSqueezeParams* params);
/* Her skin's moves for the pose the session holds now, dt seconds on (what is handed out lags behind the press: OkSqueezeParams.press_tau_s). Her body's
   session part index in out_part; up to max (vertex index, then 6 floats: the move in the mesh's own space, Unity metres,
   and the turn of its normal there), as ok_belly_wrap_deltas. Returns the count: 0 nothing moves (clear the set);
   -2 no female body; -1 bad input. out_revision as OkSqueezeStats.revision: the same value as last time means the
   same moves, nothing to draw again. By the thread that owns the session, the session idle (as ok_thigh_jiggle). */
int32_t ok_squeeze_solve(OkSession* s,float dt,int32_t* out_part,uint32_t* out_idx,float* out_d,uint32_t max,uint32_t* out_revision);
/* Her clothes' share of the last ok_squeeze_solve: up to max (session part index, vertex index, move in the garment
   mesh's own space, 3 floats), for her garments on her body skeleton lying within 4 cm of her pressed skin. Each takes the
   moves of the skin under it, in or out. Returns the count (0: clear the garments' sets), -1 bad input. */
int32_t ok_squeeze_cloth(OkSession* s,uint32_t* out_part,uint32_t* out_idx,float* out_d,uint32_t max);
/* Her garments with their own rig that follow her pressed skin now: up to max session part indices. Their vertices are
   moved in the session's own garment solve (the next pose frame after an ok_squeeze_solve), so they are to be drawn from
   it, not from a palette alone. Returns the count (0 when nothing is pressed), -1 bad input. */
int32_t ok_squeeze_cloth_own(OkSession* s,uint32_t* out_part,uint32_t max);
/* The last solve's numbers. Returns 1, -1 bad input (struct_size too small). */
int32_t ok_squeeze_stats(OkSession* s,OkSqueezeStats* out);
/* Where a region is in the pose the session holds now, no colliders needed: out9 = its apex (the vertex furthest out
   along its own outward axis), that axis (unit), then its radius across the axis, its depth along it, and 0.
   Her skeleton space, metres. Returns 1, 0 she has no such region, -1 bad input. */
int32_t ok_squeeze_probe(OkSession* s,int32_t region,float* out9);

#ifdef __cplusplus
}
#endif
