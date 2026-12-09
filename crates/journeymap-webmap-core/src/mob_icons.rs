//! Shared 2D pixel-art Minecraft mob/entity face icon registry and sprite-sheet renderer.
//!
//! Available both in `journeymap-webmap-core` (for WebMap `/resources`) and in the Horizon WASM
//! mod (`default-features = false`) for rendering real mob icons on the Fullscreen Map and Minimap.

pub const MOB_SHEET_COLS: u32 = 8;
pub const MOB_SHEET_ROWS: u32 = 8;
pub const MOB_ICON_PX: u32 = 16;
pub const MOB_SHEET_W: u32 = MOB_SHEET_COLS * MOB_ICON_PX;
pub const MOB_SHEET_H: u32 = MOB_SHEET_ROWS * MOB_ICON_PX;

#[derive(Debug, Clone, Copy)]
pub struct MobIconSpec {
    pub slug: &'static str,
    pub index: u8,
}

pub const MOB_ICON_SPECS: &[MobIconSpec] = &[
    MobIconSpec { slug: "creeper", index: 0 },
    MobIconSpec { slug: "zombie", index: 1 },
    MobIconSpec { slug: "skeleton", index: 2 },
    MobIconSpec { slug: "spider", index: 3 },
    MobIconSpec { slug: "cave_spider", index: 4 },
    MobIconSpec { slug: "enderman", index: 5 },
    MobIconSpec { slug: "witch", index: 6 },
    MobIconSpec { slug: "slime", index: 7 },
    MobIconSpec { slug: "magma_cube", index: 8 },
    MobIconSpec { slug: "blaze", index: 9 },
    MobIconSpec { slug: "ghast", index: 10 },
    MobIconSpec { slug: "phantom", index: 11 },
    MobIconSpec { slug: "drowned", index: 12 },
    MobIconSpec { slug: "husk", index: 13 },
    MobIconSpec { slug: "stray", index: 14 },
    MobIconSpec { slug: "wither_skeleton", index: 15 },
    MobIconSpec { slug: "pillager", index: 16 },
    MobIconSpec { slug: "vindicator", index: 17 },
    MobIconSpec { slug: "evoker", index: 18 },
    MobIconSpec { slug: "ravager", index: 19 },
    MobIconSpec { slug: "piglin", index: 20 },
    MobIconSpec { slug: "zombified_piglin", index: 21 },
    MobIconSpec { slug: "hoglin", index: 22 },
    MobIconSpec { slug: "strider", index: 23 },
    MobIconSpec { slug: "warden", index: 24 },
    MobIconSpec { slug: "guardian", index: 25 },
    MobIconSpec { slug: "shulker", index: 26 },
    MobIconSpec { slug: "silverfish", index: 27 },
    MobIconSpec { slug: "endermite", index: 28 },
    MobIconSpec { slug: "vex", index: 29 },
    MobIconSpec { slug: "breeze", index: 30 },
    MobIconSpec { slug: "ender_dragon", index: 31 },
    MobIconSpec { slug: "pig", index: 32 },
    MobIconSpec { slug: "cow", index: 33 },
    MobIconSpec { slug: "mooshroom", index: 34 },
    MobIconSpec { slug: "sheep", index: 35 },
    MobIconSpec { slug: "chicken", index: 36 },
    MobIconSpec { slug: "wolf", index: 37 },
    MobIconSpec { slug: "cat", index: 38 },
    MobIconSpec { slug: "fox", index: 39 },
    MobIconSpec { slug: "rabbit", index: 40 },
    MobIconSpec { slug: "horse", index: 41 },
    MobIconSpec { slug: "llama", index: 42 },
    MobIconSpec { slug: "camel", index: 43 },
    MobIconSpec { slug: "panda", index: 44 },
    MobIconSpec { slug: "polar_bear", index: 45 },
    MobIconSpec { slug: "bee", index: 46 },
    MobIconSpec { slug: "turtle", index: 47 },
    MobIconSpec { slug: "frog", index: 48 },
    MobIconSpec { slug: "axolotl", index: 49 },
    MobIconSpec { slug: "goat", index: 50 },
    MobIconSpec { slug: "sniffer", index: 51 },
    MobIconSpec { slug: "armadillo", index: 52 },
    MobIconSpec { slug: "dolphin", index: 53 },
    MobIconSpec { slug: "squid", index: 54 },
    MobIconSpec { slug: "fish", index: 55 },
    MobIconSpec { slug: "bat", index: 56 },
    MobIconSpec { slug: "villager", index: 57 },
    MobIconSpec { slug: "wandering_trader", index: 58 },
    MobIconSpec { slug: "iron_golem", index: 59 },
    MobIconSpec { slug: "snow_golem", index: 60 },
    MobIconSpec { slug: "allay", index: 61 },
    MobIconSpec { slug: "player", index: 62 },
    MobIconSpec { slug: "wither", index: 63 },
];

/// Resolves an entity ID (`minecraft:creeper`), JourneyMap resource (`minecraft:textures/entity_icon/pig/pig.png`),
/// or localized entity name (`"Zumbi"`, `"Creeper"`) into its `0..64` icon index.
#[must_use]
pub fn resolve_mob_icon_index(kind_or_resource: &str, hostile: bool) -> u8 {
    let lower = kind_or_resource.trim().to_ascii_lowercase();
    let no_ext = lower.strip_suffix(".png").unwrap_or(&lower);
    let token = no_ext
        .rsplit('/')
        .next()
        .unwrap_or(no_ext)
        .split(':')
        .next_back()
        .unwrap_or(no_ext);

    let checks = [token, no_ext];
    for s in checks {
        if s.contains("creeper") {
            return 0;
        }
        if s.contains("zombie_villager") || s.contains("aldeao zumbi") || s.contains("aldeão zumbi") {
            return 1;
        }
        if s.contains("zombified_piglin") || s.contains("zombie_pig") || s.contains("piglin-zumbi") {
            return 21;
        }
        if s.contains("zoglin") || s.contains("hoglin") {
            return 22;
        }
        if s.contains("piglin") {
            return 20;
        }
        if s.contains("drowned") || s.contains("afogado") {
            return 12;
        }
        if s.contains("husk") || s.contains("zumbi-mumia") {
            return 13;
        }
        if s.contains("zombie") || s.contains("zumbi") {
            return 1;
        }
        if s.contains("wither_skeleton") || s.contains("esqueleto wither") {
            return 15;
        }
        if s.contains("wither") {
            return 63;
        }
        if s.contains("stray") {
            return 14;
        }
        if s.contains("skeleton") || s.contains("bogged") || s.contains("esqueleto") {
            return 2;
        }
        if s.contains("cave_spider") || s.contains("aranha da caverna") {
            return 4;
        }
        if s.contains("spider") || s.contains("aranha") {
            return 3;
        }
        if s.contains("endermite") {
            return 28;
        }
        if s.contains("enderman") {
            return 5;
        }
        if s.contains("ender_dragon") || s.contains("dragao") {
            return 31;
        }
        if s.contains("witch") || s.contains("bruxa") {
            return 6;
        }
        if s.contains("magma") {
            return 8;
        }
        if s.contains("slime") {
            return 7;
        }
        if s.contains("blaze") {
            return 9;
        }
        if s.contains("ghast") {
            return 10;
        }
        if s.contains("phantom") || s.contains("fantasma") {
            return 11;
        }
        if s.contains("pillager") || s.contains("saqueador") {
            return 16;
        }
        if s.contains("vindicator") || s.contains("vingador") {
            return 17;
        }
        if s.contains("evoker") || s.contains("invocador") || s.contains("illusioner") {
            return 18;
        }
        if s.contains("ravager") || s.contains("devastador") {
            return 19;
        }
        if s.contains("strider") || s.contains("lavagante") {
            return 23;
        }
        if s.contains("warden") || s.contains("guardiao") {
            return 24;
        }
        if s.contains("guardian") {
            return 25;
        }
        if s.contains("shulker") {
            return 26;
        }
        if s.contains("silverfish") || s.contains("traca") {
            return 27;
        }
        if s.contains("vex") {
            return 29;
        }
        if s.contains("breeze") {
            return 30;
        }
        if s.contains("pig") || s.contains("porco") {
            return 32;
        }
        if s.contains("mooshroom") || s.contains("coguvaca") {
            return 34;
        }
        if s.contains("cow") || s.contains("vaca") {
            return 33;
        }
        if s.contains("sheep") || s.contains("ovelha") {
            return 35;
        }
        if s.contains("chicken") || s.contains("galinha") {
            return 36;
        }
        if s.contains("wolf") || s.contains("lobo") {
            return 37;
        }
        if s.contains("cat") || s.contains("ocelot") || s.contains("gato") || s.contains("jaguatirica") {
            return 38;
        }
        if s.contains("fox") || s.contains("raposa") {
            return 39;
        }
        if s.contains("rabbit") || s.contains("coelho") {
            return 40;
        }
        if s.contains("horse") || s.contains("donkey") || s.contains("mule") || s.contains("cavalo") {
            return 41;
        }
        if s.contains("llama") || s.contains("lhama") {
            return 42;
        }
        if s.contains("camel") || s.contains("camelo") {
            return 43;
        }
        if s.contains("panda") {
            return 44;
        }
        if s.contains("polar_bear") || s.contains("urso polar") {
            return 45;
        }
        if s.contains("bee") || s.contains("abelha") {
            return 46;
        }
        if s.contains("turtle") || s.contains("tartaruga") {
            return 47;
        }
        if s.contains("frog") || s.contains("tadpole") || s.contains("sapo") {
            return 48;
        }
        if s.contains("axolotl") || s.contains("axolote") {
            return 49;
        }
        if s.contains("goat") || s.contains("cabra") {
            return 50;
        }
        if s.contains("sniffer") || s.contains("farejador") {
            return 51;
        }
        if s.contains("armadillo") || s.contains("tatu") {
            return 52;
        }
        if s.contains("dolphin") || s.contains("golfinho") {
            return 53;
        }
        if s.contains("squid") || s.contains("lula") {
            return 54;
        }
        if s.contains("cod")
            || s.contains("salmon")
            || s.contains("fish")
            || s.contains("pufferfish")
            || s.contains("bacalhau")
            || s.contains("salmao")
            || s.contains("baiacu")
        {
            return 55;
        }
        if s.contains("bat") || s.contains("morcego") {
            return 56;
        }
        if s.contains("wandering_trader") || s.contains("vendedor") {
            return 58;
        }
        if s.contains("villager") || s.contains("librarian") || s.contains("farmer") || s.contains("aldeao") {
            return 57;
        }
        if s.contains("iron_golem") || s.contains("golem de ferro") {
            return 59;
        }
        if s.contains("snow_golem") || s.contains("golem de neve") {
            return 60;
        }
        if s.contains("allay") {
            return 61;
        }
        if s.contains("player") || s.contains("jogador") {
            return 62;
        }
    }

    if hostile { 63 } else { 32 }
}

/// Returns the `[u, v, w, h]` source rectangle (in texels of the `128x128` sheet) for `index`.
#[must_use]
pub fn mob_icon_uv(index: u8) -> [f32; 4] {
    let idx = u32::from(index % 64);
    let col = (idx % MOB_SHEET_COLS) as f32;
    let row = (idx / MOB_SHEET_COLS) as f32;
    [
        col * (MOB_ICON_PX as f32),
        row * (MOB_ICON_PX as f32),
        MOB_ICON_PX as f32,
        MOB_ICON_PX as f32,
    ]
}

fn paint_grid(rows: [&[u8; 8]; 8], palette: &[(u8, [u8; 3])]) -> [[u8; 3]; 64] {
    let mut out = [[0_u8; 3]; 64];
    for (y, row) in rows.iter().enumerate() {
        for (x, &ch) in row.iter().enumerate() {
            let color = palette
                .iter()
                .find(|(k, _)| *k == ch)
                .map_or(palette[0].1, |(_, c)| *c);
            out[y * 8 + x] = color;
        }
    }
    out
}

/// Renders an iconic `8x8` pixel-art face grid (`row-major`, 64 RGB pixels) for mob slot `index`.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn mob_face_8x8(index: u8) -> [[u8; 3]; 64] {
    match index % 64 {
        // 0: Creeper
        0 => paint_grid(
            [
                b"GGLLGGDG",
                b"GDGGGGGG",
                b"GKKGGKKG",
                b"GKKGGKKG",
                b"GGGKGGGD",
                b"GGKKKGGG",
                b"GGKKKGGG",
                b"GGKGDKGG",
            ],
            &[
                (b'G', [78, 178, 66]),
                (b'L', [118, 214, 102]),
                (b'D', [46, 128, 42]),
                (b'K', [18, 22, 18]),
            ],
        ),
        // 1: Zombie
        1 => paint_grid(
            [
                b"DDDDDDDD",
                b"DGDDDDGD",
                b"GGGGGGGG",
                b"GKKGGKKG",
                b"GGGGGGGG",
                b"GGDDDDGG",
                b"GGDDDDGG",
                b"GGGGGGGG",
            ],
            &[
                (b'G', [92, 152, 86]),
                (b'D', [58, 104, 56]),
                (b'K', [18, 22, 18]),
            ],
        ),
        // 2: Skeleton
        2 => paint_grid(
            [
                b"WWWWGWWW",
                b"WWWWWWWW",
                b"WGWWWWGW",
                b"WKKWWKKW",
                b"WWWWKKWW",
                b"WWKKKKWW",
                b"WGWWWWGW",
                b"WWWWWWWW",
            ],
            &[
                (b'W', [216, 216, 214]),
                (b'G', [176, 176, 174]),
                (b'K', [28, 28, 30]),
            ],
        ),
        // 3: Spider
        3 => paint_grid(
            [
                b"DDDDDDDD",
                b"DKDDDDKD",
                b"DRDKDKRD",
                b"DDDDDDDD",
                b"DRRKKRRD",
                b"DDDDDDDD",
                b"DKDDDDKD",
                b"DDDDDDDD",
            ],
            &[
                (b'D', [44, 38, 46]),
                (b'K', [24, 20, 26]),
                (b'R', [224, 36, 36]),
            ],
        ),
        // 4: Cave Spider
        4 => paint_grid(
            [
                b"BBBBBBBB",
                b"BKBBBBKB",
                b"BRBKBKRB",
                b"BBBBBBBB",
                b"BRRKKRRB",
                b"BBBBBBBB",
                b"BKBBBBKB",
                b"BBBBBBBB",
            ],
            &[
                (b'B', [24, 68, 78]),
                (b'K', [14, 34, 42]),
                (b'R', [236, 42, 42]),
            ],
        ),
        // 5: Enderman
        5 => paint_grid(
            [
                b"KKKKKKKK",
                b"KKDKKDKK",
                b"KKKKKKKK",
                b"PPMKKMPP",
                b"KKKKKKKK",
                b"KKDKKDKK",
                b"KKKKKKKK",
                b"KKKKKKKK",
            ],
            &[
                (b'K', [18, 16, 22]),
                (b'D', [32, 28, 38]),
                (b'P', [224, 120, 255]),
                (b'M', [246, 204, 255]),
            ],
        ),
        // 6: Witch
        6 => paint_grid(
            [
                b"PPPPPPPP",
                b"BBBBBBBB",
                b"SKKKKKKS",
                b"SWGNNWGS",
                b"SSNNNSSS",
                b"SSNNNGSS",
                b"SSKKKKSS",
                b"SSSSSSSS",
            ],
            &[
                (b'P', [38, 26, 52]),
                (b'B', [66, 126, 62]),
                (b'S', [194, 152, 122]),
                (b'K', [42, 32, 28]),
                (b'W', [240, 240, 240]),
                (b'G', [126, 62, 156]),
                (b'N', [156, 114, 88]),
            ],
        ),
        // 7: Slime
        7 => paint_grid(
            [
                b"LLLLLLLL",
                b"LGGGGGGGL"[..8].try_into().unwrap(),
                b"LGKKGGKK"[..8].try_into().unwrap(),
                b"LGKKGGKK"[..8].try_into().unwrap(),
                b"LGGGGGGGL"[..8].try_into().unwrap(),
                b"LGGKKGGG"[..8].try_into().unwrap(),
                b"LGGGGGGGL"[..8].try_into().unwrap(),
                b"LLLLLLLL",
            ],
            &[
                (b'L', [130, 214, 112]),
                (b'G', [92, 184, 76]),
                (b'K', [28, 56, 24]),
            ],
        ),
        // 8: Magma Cube
        8 => paint_grid(
            [
                b"DDDDDDDD",
                b"DDKKKKDD",
                b"DYYDDYYD",
                b"DOODDOOD",
                b"DDDDDDDD",
                b"DDYYYYDD",
                b"DDOOOODD",
                b"DDDDDDDD",
            ],
            &[
                (b'D', [44, 22, 20]),
                (b'K', [76, 36, 28]),
                (b'Y', [248, 212, 56]),
                (b'O', [236, 118, 24]),
            ],
        ),
        // 9: Blaze
        9 => paint_grid(
            [
                b"YYYYYYYY",
                b"YOOOOOOY",
                b"YOYYYYOY",
                b"YKWYYWKY",
                b"YYYYYYYY",
                b"YYOOOOYY",
                b"YYYYYYYY",
                b"OOOOOOOO",
            ],
            &[
                (b'Y', [248, 204, 52]),
                (b'O', [216, 128, 26]),
                (b'K', [46, 24, 12]),
                (b'W', [255, 250, 210]),
            ],
        ),
        // 10: Ghast
        10 => paint_grid(
            [
                b"GGGGGGGG",
                b"GWWWWWWG",
                b"GWKWWKWG",
                b"GWKWWKWG",
                b"GWBWWBWG",
                b"GWWKKWWG",
                b"GWKWWKWG",
                b"GGGGGGGG",
            ],
            &[
                (b'W', [244, 244, 246]),
                (b'G', [206, 208, 214]),
                (b'B', [164, 174, 188]),
                (b'K', [52, 54, 62]),
            ],
        ),
        // 11: Phantom
        11 => paint_grid(
            [
                b"BBBBBBBB",
                b"BDDDDDDB",
                b"BGGDDGGB",
                b"BDGGGGDB",
                b"BDDDDDDB",
                b"BWWWWWWB",
                b"BDDDDDDB",
                b"BBBBBBBB",
            ],
            &[
                (b'B', [64, 78, 126]),
                (b'D', [42, 50, 86]),
                (b'G', [98, 244, 132]),
                (b'W', [204, 204, 198]),
            ],
        ),
        // 12: Drowned
        12 => paint_grid(
            [
                b"DDDDDDDD",
                b"DCCDDCCD",
                b"CCCCCCCC",
                b"CWWCCWWC",
                b"CCCCCCCC",
                b"CCDDDDCC",
                b"CCDWWCDC",
                b"CCCCCCCC",
            ],
            &[
                (b'C', [74, 154, 142]),
                (b'D', [34, 88, 84]),
                (b'W', [124, 252, 232]),
            ],
        ),
        // 13: Husk
        13 => paint_grid(
            [
                b"BBBBBBBB",
                b"BTBBBBTB",
                b"TTTTTTTT",
                b"TKKTTKKT",
                b"TTTTTTTT",
                b"TTBBBBTT",
                b"TTTTTTTT",
                b"BBBBTTTT",
            ],
            &[
                (b'T', [188, 166, 126]),
                (b'B', [118, 98, 70]),
                (b'K', [36, 30, 24]),
            ],
        ),
        // 14: Stray
        14 => paint_grid(
            [
                b"DDDDDDDD",
                b"DWWWWWDW",
                b"DWWWWWDW",
                b"DWKKWKKD",
                b"DWWWKKWD",
                b"DWKKKKWD",
                b"DWWWWWWWD"[..8].try_into().unwrap(),
                b"DDDDDDDD",
            ],
            &[
                (b'W', [192, 214, 224]),
                (b'D', [72, 92, 108]),
                (b'K', [28, 42, 54]),
            ],
        ),
        // 15: Wither Skeleton
        15 => paint_grid(
            [
                b"DDDDDDDD",
                b"DDDDDDDD",
                b"DGGGGGGD",
                b"DGGWWGGD",
                b"DDDDKKDD",
                b"DDKKKKDD",
                b"DDDDDDDD",
                b"DDDDDDDD",
            ],
            &[
                (b'D', [46, 46, 50]),
                (b'G', [72, 72, 78]),
                (b'W', [192, 192, 198]),
                (b'K', [18, 18, 22]),
            ],
        ),
        // 16: Pillager
        16 => paint_grid(
            [
                b"DDDDDDDD",
                b"KKKKKKKK",
                b"GKKGGKKG",
                b"GWKGGKWG",
                b"GGGNNNGG",
                b"GGGNNNGG",
                b"GGKKKKGG",
                b"GGGGGGGG",
            ],
            &[
                (b'G', [146, 152, 152]),
                (b'D', [86, 88, 94]),
                (b'K', [34, 34, 38]),
                (b'W', [68, 164, 72]),
                (b'N', [114, 118, 118]),
            ],
        ),
        // 17: Vindicator
        17 => paint_grid(
            [
                b"DDDDDDDD",
                b"DDGGGGDD",
                b"GKKGGKKG",
                b"GBKGGKBG",
                b"GGGNNNGG",
                b"GGGNNNGG",
                b"GGKKKKGG",
                b"GGGGGGGG",
            ],
            &[
                (b'G', [146, 152, 152]),
                (b'D', [64, 52, 46]),
                (b'K', [34, 34, 38]),
                (b'B', [56, 146, 212]),
                (b'N', [114, 118, 118]),
            ],
        ),
        // 18: Evoker
        18 => paint_grid(
            [
                b"YYYYYYYY",
                b"DDGGGGDD",
                b"GKKGGKKG",
                b"GEKGGKEG",
                b"GGGNNNGG",
                b"GGGNNNGG",
                b"GGKKKKGG",
                b"YYYYYYYY",
            ],
            &[
                (b'G', [146, 152, 152]),
                (b'D', [46, 46, 52]),
                (b'K', [32, 32, 36]),
                (b'E', [76, 192, 92]),
                (b'N', [114, 118, 118]),
                (b'Y', [224, 188, 56]),
            ],
        ),
        // 19: Ravager
        19 => paint_grid(
            [
                b"DDDDDDDD",
                b"KKKKKKKK",
                b"DGGDDGGD",
                b"DRKDDKRD",
                b"DDDDDDDD",
                b"DDNNNNDD",
                b"DWNNNNWD",
                b"DDDDDDDD",
            ],
            &[
                (b'D', [88, 92, 96]),
                (b'G', [58, 60, 66]),
                (b'K', [28, 28, 32]),
                (b'R', [192, 64, 56]),
                (b'N', [118, 122, 126]),
                (b'W', [230, 224, 206]),
            ],
        ),
        // 20: Piglin
        20 => paint_grid(
            [
                b"PPPPPPPP",
                b"PPDDDDPP",
                b"PWKPPKWP",
                b"PPPPPPPP",
                b"PPSSSSPP",
                b"PWSKKSWP",
                b"PWSSSSWP",
                b"PPPPPPPP",
            ],
            &[
                (b'P', [226, 154, 142]),
                (b'D', [176, 102, 94]),
                (b'S', [244, 178, 168]),
                (b'W', [248, 246, 236]),
                (b'K', [42, 30, 30]),
            ],
        ),
        // 21: Zombified Piglin
        21 => paint_grid(
            [
                b"PPPPGGGG",
                b"PPPPGGGG",
                b"PWKGGKKG",
                b"PPPPGGGG",
                b"PPSSSSGG",
                b"PWSKKSGG",
                b"PPSSSSGG",
                b"PPGGGGGG",
            ],
            &[
                (b'P', [222, 142, 134]),
                (b'G', [104, 156, 78]),
                (b'S', [244, 172, 162]),
                (b'W', [246, 246, 236]),
                (b'K', [30, 32, 26]),
            ],
        ),
        // 22: Hoglin
        22 => paint_grid(
            [
                b"BBBBBBBB",
                b"BDDDDDDB",
                b"BRBWWBRB",
                b"BBBBBBBB",
                b"BWWWWWWB",
                b"WBDKKDBW",
                b"WBDDDDBW",
                b"BBBBBBBB",
            ],
            &[
                (b'B', [168, 102, 84]),
                (b'D', [118, 62, 52]),
                (b'W', [246, 238, 220]),
                (b'R', [214, 52, 46]),
                (b'K', [42, 24, 22]),
            ],
        ),
        // 23: Strider
        23 => paint_grid(
            [
                b"GGMMMMGG",
                b"MMMMMMMM",
                b"MDDDDDDM",
                b"MWKMMKWM",
                b"MWKMMKWM",
                b"MMMMMMMM",
                b"MMDDDDMM",
                b"MMMMMMMM",
            ],
            &[
                (b'M', [172, 58, 72]),
                (b'D', [124, 38, 52]),
                (b'G', [168, 168, 174]),
                (b'W', [228, 226, 222]),
                (b'K', [54, 48, 52]),
            ],
        ),
        // 24: Warden
        24 => paint_grid(
            [
                b"CCDDDDCC",
                b"CDDDDDDC",
                b"DDCCDDCC",
                b"DDDDDDDD",
                b"DDCCCCDD",
                b"DCCCCCCDD"[..8].try_into().unwrap(),
                b"DDDDDDDD",
                b"CCDDDDCC",
            ],
            &[
                (b'D', [16, 42, 52]),
                (b'C', [56, 220, 212]),
            ],
        ),
        // 25: Guardian
        25 => paint_grid(
            [
                b"OCCCCCCOO"[..8].try_into().unwrap(),
                b"CCCCCCCC",
                b"CCWWWWCC",
                b"CCWRRWCC",
                b"CCWKKWCC",
                b"CCWWWWCC",
                b"CCCCCCCC",
                b"OCCCCCCOO"[..8].try_into().unwrap(),
            ],
            &[
                (b'C', [72, 138, 128]),
                (b'O', [216, 124, 62]),
                (b'W', [242, 240, 234]),
                (b'R', [204, 68, 54]),
                (b'K', [28, 28, 34]),
            ],
        ),
        // 26: Shulker
        26 => paint_grid(
            [
                b"PPPPPPPP",
                b"PPPPPPPP",
                b"CCCCCCCC",
                b"CKKCCKKC",
                b"CCCCCCCC",
                b"CCKKKKCC",
                b"PPPPPPPP",
                b"PPPPPPPP",
            ],
            &[
                (b'P', [146, 104, 148]),
                (b'C', [240, 228, 204]),
                (b'K', [38, 34, 40]),
            ],
        ),
        // 27: Silverfish
        27 => paint_grid(
            [
                b"GGGGGGGG",
                b"GDGGGGDG",
                b"GKKKKKKG",
                b"GRGKKGRG",
                b"GGGGGGGG",
                b"DDDDDDDD",
                b"GGGGGGGG",
                b"DDDDDDDD",
            ],
            &[
                (b'G', [166, 174, 178]),
                (b'D', [106, 114, 120]),
                (b'K', [42, 46, 52]),
                (b'R', [204, 48, 48]),
            ],
        ),
        // 28: Endermite
        28 => paint_grid(
            [
                b"DDDDDDDD",
                b"DPPPPPPD",
                b"DPMMMPPD",
                b"DPPMMPPD",
                b"DPPPPPPD",
                b"DDDDDDDD",
                b"DPPPPPPD",
                b"DDDDDDDD",
            ],
            &[
                (b'D', [36, 22, 48]),
                (b'P', [88, 52, 118]),
                (b'M', [224, 116, 248]),
            ],
        ),
        // 29: Vex
        29 => paint_grid(
            [
                b"BBBBBBBB",
                b"BCCCCCCB",
                b"BCKCCKCB",
                b"BCWCCWCB",
                b"BCCCCCCB",
                b"BCKKKKCB",
                b"BCCCCCCB",
                b"BBBBBBBB",
            ],
            &[
                (b'B', [96, 126, 162]),
                (b'C', [178, 202, 224]),
                (b'K', [42, 56, 76]),
                (b'W', [236, 86, 86]),
            ],
        ),
        // 30: Breeze
        30 => paint_grid(
            [
                b"BBBBBBBB",
                b"BCCCCCCB",
                b"BCWWWWCB",
                b"BCKWWKCB",
                b"BCCCCCCB",
                b"BCWWWWCB",
                b"BBBBBBBB",
                b"DDDDDDDD",
            ],
            &[
                (b'B', [126, 152, 206]),
                (b'C', [182, 204, 240]),
                (b'W', [120, 244, 255]),
                (b'K', [52, 74, 122]),
                (b'D', [88, 110, 166]),
            ],
        ),
        // 31: Ender Dragon
        31 => paint_grid(
            [
                b"DDDDDDDD",
                b"KKKKKKKK",
                b"KPPKKPPK",
                b"KMMKKMMK",
                b"KKKKKKKK",
                b"KKDDDDKK",
                b"KDDDDDDK",
                b"KKKKKKKK",
            ],
            &[
                (b'K', [20, 18, 24]),
                (b'D', [48, 44, 56]),
                (b'P', [218, 92, 248]),
                (b'M', [248, 198, 255]),
            ],
        ),
        // 32: Pig
        32 => paint_grid(
            [
                b"PPPPPPPP",
                b"PPPPPPPP",
                b"KWPPPPWK",
                b"PPSSSSPP",
                b"PPKSSKPP",
                b"PPSSSSPP",
                b"PPPPPPPP",
                b"PPPPPPPP",
            ],
            &[
                (b'P', [240, 158, 168]),
                (b'S', [248, 196, 204]),
                (b'W', [252, 252, 252]),
                (b'K', [28, 24, 26]),
            ],
        ),
        // 33: Cow
        33 => paint_grid(
            [
                b"WBBBBBBW",
                b"BBBBWWWW",
                b"KWBBBBWK",
                b"BBBBBBBB",
                b"BBGGGGGB",
                b"BGKGGKGB",
                b"BBGGGGGB",
                b"BBBBBBBB",
            ],
            &[
                (b'B', [84, 56, 38]),
                (b'W', [234, 232, 228]),
                (b'G', [194, 178, 170]),
                (b'K', [28, 26, 26]),
            ],
        ),
        // 34: Mooshroom
        34 => paint_grid(
            [
                b"WRRRRRRW",
                b"RRRRWWWW",
                b"KWRRRRWK",
                b"RRRRRRRR",
                b"RRGGGGGR",
                b"RGKGGKGR",
                b"RRGGGGGR",
                b"RRRRRRRR",
            ],
            &[
                (b'R', [168, 42, 42]),
                (b'W', [238, 234, 230]),
                (b'G', [204, 176, 168]),
                (b'K', [28, 24, 24]),
            ],
        ),
        // 35: Sheep
        35 => paint_grid(
            [
                b"WWWWWWWW",
                b"WSSSSSSW",
                b"WSWSSWSW",
                b"WSKSSKSW",
                b"WSSSSSSW",
                b"WSSPPSSW",
                b"WWWWWWWW",
                b"WWWWWWWW",
            ],
            &[
                (b'W', [236, 236, 232]),
                (b'S', [224, 186, 158]),
                (b'P', [238, 158, 160]),
                (b'K', [36, 34, 34]),
            ],
        ),
        // 36: Chicken
        36 => paint_grid(
            [
                b"WWWWWWWW",
                b"WWWWWWWW",
                b"WKWWWWKW",
                b"WYYYYYYW",
                b"WYYYYYYW",
                b"WWWRRWWW",
                b"WWWRRWWW",
                b"WWWWWWWW",
            ],
            &[
                (b'W', [246, 246, 246]),
                (b'Y', [224, 166, 36]),
                (b'R', [216, 46, 46]),
                (b'K', [26, 26, 28]),
            ],
        ),
        // 37: Wolf
        37 => paint_grid(
            [
                b"GGGGGGGG",
                b"GGGGGGGG",
                b"WKGGGGKW",
                b"GGGGGGGG",
                b"GGDDDDGG",
                b"GGDKKDGG",
                b"GGDDDDGG",
                b"GGGGGGGG",
            ],
            &[
                (b'G', [210, 212, 214]),
                (b'D', [132, 134, 138]),
                (b'W', [252, 252, 252]),
                (b'K', [28, 28, 30]),
            ],
        ),
        // 38: Cat
        38 => paint_grid(
            [
                b"OODDDDOO",
                b"OOOOOOOO",
                b"OGOOOOOG",
                b"OKOOOOOK",
                b"OOOPPPPP"[..8].try_into().unwrap(),
                b"OOOPKPOO",
                b"OOOWWWOO",
                b"OOOOOOOO",
            ],
            &[
                (b'O', [236, 156, 72]),
                (b'D', [182, 108, 46]),
                (b'G', [86, 204, 86]),
                (b'P', [242, 164, 174]),
                (b'W', [246, 242, 234]),
                (b'K', [28, 28, 28]),
            ],
        ),
        // 39: Fox
        39 => paint_grid(
            [
                b"OOKKKKOO",
                b"OOOOOOOO",
                b"OWKWWKWO",
                b"OOOOOOOO",
                b"WWOOOOOW"[..8].try_into().unwrap(),
                b"WWOKKOWW",
                b"WWWWWWWW",
                b"OOOOOOOO",
            ],
            &[
                (b'O', [226, 114, 38]),
                (b'W', [246, 244, 240]),
                (b'K', [36, 30, 28]),
            ],
        ),
        // 40: Rabbit
        40 => paint_grid(
            [
                b"BBWWWWBB",
                b"BBBBBBBB",
                b"BKBBBBKB",
                b"BBBBBBBB",
                b"BBBPPBBB",
                b"BBWWWWBB",
                b"BBBBBBBB",
                b"BBBBBBBB",
            ],
            &[
                (b'B', [168, 132, 98]),
                (b'P', [234, 148, 160]),
                (b'W', [228, 222, 212]),
                (b'K', [32, 26, 24]),
            ],
        ),
        // 41: Horse
        41 => paint_grid(
            [
                b"BBBWWBBB",
                b"BBBWWBBB",
                b"BKWWWWKB",
                b"BBBWWBBB",
                b"BBDDDDDB"[..8].try_into().unwrap(),
                b"BDKDDKDB",
                b"BBDDDDDB"[..8].try_into().unwrap(),
                b"BBBBBBBB",
            ],
            &[
                (b'B', [132, 76, 44]),
                (b'D', [86, 52, 34]),
                (b'W', [234, 232, 228]),
                (b'K', [24, 20, 20]),
            ],
        ),
        // 42: Llama
        42 => paint_grid(
            [
                b"WWWWWWWW",
                b"WWWWWWWW",
                b"WKWWWWKW",
                b"WWTTTTWW",
                b"WTTTTTTW",
                b"WTKKTKWW"[..8].try_into().unwrap(),
                b"WWTTTTWW",
                b"WWWWWWWW",
            ],
            &[
                (b'W', [232, 224, 208]),
                (b'T', [194, 168, 134]),
                (b'K', [36, 32, 30]),
            ],
        ),
        // 43: Camel
        43 => paint_grid(
            [
                b"TTTTTTTT",
                b"TDTTTTDT",
                b"TKTTTTKT",
                b"TTTTTTTT",
                b"TTDDDDTT",
                b"TDKDDKDT",
                b"TTTTTTTT",
                b"TTTTTTTT",
            ],
            &[
                (b'T', [214, 174, 108]),
                (b'D', [168, 128, 72]),
                (b'K', [42, 32, 24]),
            ],
        ),
        // 44: Panda
        44 => paint_grid(
            [
                b"KKWWWWKK",
                b"WWWWWWWW",
                b"WKKWWKKW",
                b"WKKWWKKW",
                b"WWWKKWWW",
                b"WWWWWWWW",
                b"WWKKKKWW",
                b"WWWWWWWW",
            ],
            &[
                (b'W', [244, 244, 242]),
                (b'K', [32, 32, 36]),
            ],
        ),
        // 45: Polar Bear
        45 => paint_grid(
            [
                b"WWWWWWWW",
                b"WWWWWWWW",
                b"WKWWWWKW",
                b"WWWWWWWW",
                b"WWGGGGWW",
                b"WWGKKGWW",
                b"WWGGGGWW",
                b"WWWWWWWW",
            ],
            &[
                (b'W', [242, 246, 250]),
                (b'G', [206, 214, 222]),
                (b'K', [28, 30, 34]),
            ],
        ),
        // 46: Bee
        46 => paint_grid(
            [
                b"DDDDDDDD",
                b"YYYYYYYY",
                b"KKYYYYKK",
                b"KBYKKYBK",
                b"KKYYYYKK",
                b"DDDDDDDD",
                b"YYYYYYYY",
                b"DDDDDDDD",
            ],
            &[
                (b'Y', [244, 198, 48]),
                (b'D', [78, 52, 24]),
                (b'K', [26, 24, 28]),
                (b'B', [126, 216, 252]),
            ],
        ),
        // 47: Turtle
        47 => paint_grid(
            [
                b"GGGGGGGG",
                b"GDGGGGDG",
                b"GKGGGGKG",
                b"GGGGGGGG",
                b"GDDDDDDG",
                b"GGGGGGGG",
                b"GDDDDDDG",
                b"GGGGGGGG",
            ],
            &[
                (b'G', [68, 146, 62]),
                (b'D', [46, 102, 44]),
                (b'K', [24, 28, 24]),
            ],
        ),
        // 48: Frog
        48 => paint_grid(
            [
                b"KKOOOOOK"[..8].try_into().unwrap(),
                b"WOOOOOOW",
                b"OOOOOOOO",
                b"OOOOOOOO",
                b"OCCCCCCOO"[..8].try_into().unwrap(),
                b"CCCCCCCC",
                b"OOOOOOOO",
                b"DDDDDDDD",
            ],
            &[
                (b'O', [218, 128, 58]),
                (b'D', [174, 92, 42]),
                (b'C', [240, 214, 178]),
                (b'W', [248, 244, 224]),
                (b'K', [28, 26, 24]),
            ],
        ),
        // 49: Axolotl
        49 => paint_grid(
            [
                b"MPPPPPPM",
                b"MPPPPPPM",
                b"PPKPPKPP",
                b"PPPPPPPP",
                b"PPPKKPPP",
                b"PPPPPPPP",
                b"MPPPPPPM",
                b"PPPPPPPP",
            ],
            &[
                (b'P', [248, 174, 204]),
                (b'M', [224, 96, 152]),
                (b'K', [34, 26, 36]),
            ],
        ),
        // 50: Goat
        50 => paint_grid(
            [
                b"DDWWWWDD",
                b"DDWWWWDD",
                b"WWWWWWWW",
                b"WKWGGWKW",
                b"WWWWWWWW",
                b"WWGGGGWW",
                b"WWGGGGWW",
                b"WWWWWWWW",
            ],
            &[
                (b'W', [236, 230, 218]),
                (b'D', [98, 92, 84]),
                (b'G', [182, 172, 158]),
                (b'K', [36, 34, 32]),
            ],
        ),
        // 51: Sniffer
        51 => paint_grid(
            [
                b"GGGGGGGG",
                b"RRRRRRRR",
                b"RKRRRRKR",
                b"RRYYYYRR",
                b"RYYYYYYR",
                b"RYKYYKYR",
                b"RYYYYYYR",
                b"RRRRRRRR",
            ],
            &[
                (b'R', [148, 52, 46]),
                (b'G', [82, 134, 62]),
                (b'Y', [222, 198, 126]),
                (b'K', [36, 30, 26]),
            ],
        ),
        // 52: Armadillo
        52 => paint_grid(
            [
                b"DDDDDDDD",
                b"TTTTTTTT",
                b"TKTTTTKT",
                b"TTTTTTTT",
                b"TTDDDDTT",
                b"TTTTTTTT",
                b"DDDDDDDD",
                b"TTTTTTTT",
            ],
            &[
                (b'T', [176, 124, 102]),
                (b'D', [124, 82, 68]),
                (b'K', [28, 24, 24]),
            ],
        ),
        // 53: Dolphin
        53 => paint_grid(
            [
                b"BBBBBBBB",
                b"BBBBBBBB",
                b"BKBBBBKB",
                b"BBBBBBBB",
                b"BCCCCCCB",
                b"BCCCCCCB",
                b"BBBBBBBB",
                b"BBBBBBBB",
            ],
            &[
                (b'B', [124, 154, 186]),
                (b'C', [188, 208, 224]),
                (b'K', [26, 34, 46]),
            ],
        ),
        // 54: Squid
        54 => paint_grid(
            [
                b"BBBBBBBB",
                b"BDDDDDDB",
                b"BWWBBWWB",
                b"BWKBBKWB",
                b"BBBBBBBB",
                b"BDDDDDDB",
                b"BKBKBKBK",
                b"BKBKBKBK",
            ],
            &[
                (b'B', [56, 84, 114]),
                (b'D', [36, 56, 82]),
                (b'W', [222, 232, 240]),
                (b'K', [24, 32, 44]),
            ],
        ),
        // 55: Fish
        55 => paint_grid(
            [
                b"OOOOOOOO",
                b"OYYYYYYO",
                b"OYWKKWYO",
                b"OYYYYYYO",
                b"OCCCCCCOO"[..8].try_into().unwrap(),
                b"OCCCCCCOO"[..8].try_into().unwrap(),
                b"OYYYYYYO",
                b"OOOOOOOO",
            ],
            &[
                (b'O', [218, 124, 46]),
                (b'Y', [242, 168, 72]),
                (b'C', [92, 178, 198]),
                (b'W', [246, 246, 246]),
                (b'K', [24, 24, 28]),
            ],
        ),
        // 56: Bat
        56 => paint_grid(
            [
                b"KBBBBBBK",
                b"KKBBBBKK",
                b"BBBBBBBB",
                b"BKBBBBKB",
                b"BBBBBBBB",
                b"BBDDDDDB"[..8].try_into().unwrap(),
                b"BBBBBBBB",
                b"DDDDDDDD",
            ],
            &[
                (b'B', [82, 64, 54]),
                (b'D', [54, 42, 36]),
                (b'K', [26, 22, 22]),
            ],
        ),
        // 57: Villager
        57 => paint_grid(
            [
                b"TTTTTTTT",
                b"TTTTTTTT",
                b"TKKKKKKT",
                b"TWGNNWGT",
                b"TTNNNTTK"[..8].try_into().unwrap(),
                b"TTNNNTTT",
                b"TTTTTTTT",
                b"TTTTTTTT",
            ],
            &[
                (b'T', [188, 140, 108]),
                (b'N', [156, 108, 82]),
                (b'K', [48, 36, 28]),
                (b'W', [242, 242, 242]),
                (b'G', [68, 152, 74]),
            ],
        ),
        // 58: Wandering Trader
        58 => paint_grid(
            [
                b"BBBBBBBB",
                b"BYYYYYYB",
                b"TKKKKKKT",
                b"TWGNNWGT",
                b"TTNNNTTT",
                b"TTNNNTTT",
                b"TTTTTTTT",
                b"BBBBBBBB",
            ],
            &[
                (b'B', [44, 76, 156]),
                (b'Y', [228, 186, 56]),
                (b'T', [188, 140, 108]),
                (b'N', [156, 108, 82]),
                (b'K', [42, 32, 26]),
                (b'W', [242, 242, 242]),
                (b'G', [68, 152, 74]),
            ],
        ),
        // 59: Iron Golem
        59 => paint_grid(
            [
                b"WGGGGGGW",
                b"VGGWWWWW",
                b"KRWNNWRK",
                b"WWWNWWWW",
                b"WWWNWWWW",
                b"WWGGGGWW",
                b"WWWWWWWW",
                b"GGGGGGGG",
            ],
            &[
                (b'W', [216, 212, 206]),
                (b'G', [168, 164, 158]),
                (b'N', [182, 168, 154]),
                (b'R', [196, 48, 42]),
                (b'V', [74, 142, 58]),
                (b'K', [36, 36, 38]),
            ],
        ),
        // 60: Snow Golem (pumpkin face)
        60 => paint_grid(
            [
                b"OOOOOOOO",
                b"OOOOOOOO",
                b"OKOOOOOK",
                b"OOOOOOOO",
                b"OKOKOKOK",
                b"OOKKKKOO",
                b"OOOOOOOO",
                b"WWWWWWWW",
            ],
            &[
                (b'O', [222, 128, 34]),
                (b'K', [68, 38, 14]),
                (b'W', [244, 248, 252]),
            ],
        ),
        // 61: Allay
        61 => paint_grid(
            [
                b"CCCCCCCC",
                b"CCCCCCCC",
                b"CWWCCWWC",
                b"CWWCCWWC",
                b"CCCCCCCC",
                b"CCDDDDCC",
                b"CCCCCCCC",
                b"BBBBBBBB",
            ],
            &[
                (b'C', [86, 224, 248]),
                (b'B', [56, 178, 218]),
                (b'D', [38, 134, 178]),
                (b'W', [236, 252, 255]),
            ],
        ),
        // 62: Player (Steve-style)
        62 => paint_grid(
            [
                b"HHHHHHHH",
                b"HHHHHHHH",
                b"HSSSSSSH",
                b"SWBSSWBS",
                b"SSNNNNSS",
                b"SSBBBBSS",
                b"SSSSBSSS",
                b"SSSSSSSS",
            ],
            &[
                (b'S', [196, 150, 122]),
                (b'H', [68, 46, 30]),
                (b'W', [244, 244, 244]),
                (b'B', [72, 108, 198]),
                (b'N', [156, 108, 82]),
            ],
        ),
        // 63: Wither / Generic Boss / Hostile fallback
        _ => paint_grid(
            [
                b"DDDDDDDD",
                b"KKKKKKKK",
                b"KWWKKWWK",
                b"KKKKKKKW",
                b"KKWWWWKK",
                b"DDDDDDDD",
                b"KKKKKKKK",
                b"DDDDDDDD",
            ],
            &[
                (b'K', [32, 32, 38]),
                (b'D', [58, 58, 66]),
                (b'W', [196, 212, 232]),
            ],
        ),
    }
}

/// Renders the full `128x128` RGBA8 mob sprite sheet (`8x8` slots, `16x16` pixels each).
#[must_use]
pub fn render_mob_sheet_rgba() -> Vec<u8> {
    let mut rgba = vec![0_u8; (MOB_SHEET_W * MOB_SHEET_H * 4) as usize];
    for idx in 0..64_u8 {
        let face = mob_face_8x8(idx);
        let col = u32::from(idx) % MOB_SHEET_COLS;
        let row = u32::from(idx) / MOB_SHEET_COLS;
        let ox = col * MOB_ICON_PX;
        let oy = row * MOB_ICON_PX;

        for fy in 0..8_u32 {
            for fx in 0..8_u32 {
                let rgb = face[(fy * 8 + fx) as usize];
                for dy in 0..2_u32 {
                    for dx in 0..2_u32 {
                        let px = ox + fx * 2 + dx;
                        let py = oy + fy * 2 + dy;
                        let off = ((py * MOB_SHEET_W + px) * 4) as usize;
                        rgba[off] = rgb[0];
                        rgba[off + 1] = rgb[1];
                        rgba[off + 2] = rgb[2];
                        rgba[off + 3] = 255;
                    }
                }
            }
        }
    }
    rgba
}

/// Renders a single square `size x size` RGBA8 mob face icon with a crisp 1px border
/// (crimson-red for hostile mobs, dark slate for peaceful/neutral entities).
#[must_use]
pub fn render_mob_icon_rgba(index: u8, size: u32, hostile_border: bool) -> Vec<u8> {
    let size = size.max(10);
    let mut rgba = vec![0_u8; (size * size * 4) as usize];
    let face = mob_face_8x8(index);
    let inner = size - 2;
    let border = if hostile_border {
        [188_u8, 42, 42, 255]
    } else {
        [24_u8, 26, 32, 255]
    };

    for y in 0..size {
        for x in 0..size {
            let off = ((y * size + x) * 4) as usize;
            if x == 0 || y == 0 || x + 1 == size || y + 1 == size {
                rgba[off..off + 4].copy_from_slice(&border);
            } else {
                let fx = ((x - 1) * 8 / inner).min(7);
                let fy = ((y - 1) * 8 / inner).min(7);
                let rgb = face[(fy * 8 + fx) as usize];
                rgba[off] = rgb[0];
                rgba[off + 1] = rgb[1];
                rgba[off + 2] = rgb[2];
                rgba[off + 3] = 255;
            }
        }
    }

    rgba
}
