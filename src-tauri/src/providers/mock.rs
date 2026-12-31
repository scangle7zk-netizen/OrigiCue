//! Built-in zero-network Mock provider for out-of-the-box offline demonstration and refinement.
//! Ported and enhanced from `D:\anti\origicue\src\lib\ai\mock-reverse.ts`.

use std::collections::HashMap;
use std::time::Instant;

use serde_json::{json, Value};

use crate::error::{AppError, AppResult};
use crate::models::{
    BoardFieldDef, BoardFieldType, BoardMapDirection, BoardMapEdgeType, BoardSelectOption,
    BoardViewMode, GeneratedBoardMapDraft, GeneratedBoardMapEdge, GeneratedBoardMapGroup,
    GeneratedBoardMapItemNode, GeneratedBoardMapNoteNode, GeneratedBoardSampleItem,
    GeneratedBoardSchema, KnowledgeItemKind, MediaKind, OrganizeResult, ProviderKind,
    ProviderModelListResult, ProviderTestResult, ReverseStructuredTags, ReverseTargetPresets,
    StyleBias,
};
use crate::prompts::ParsedReverseOutput;
use crate::providers::parser::{
    enrich_map_draft_existing_item_hints, resolve_existing_category_name,
};
use crate::providers::traits::{
    BoxFuture, ProviderBoardMapInput, ProviderBoardMapOutput, ProviderBoardSchemaInput,
    ProviderBoardSchemaOutput, ProviderCallContext, ProviderOrganizeInput, ProviderOrganizeOutput,
    ProviderRawOutput, ProviderReverseInput, ReverseProvider,
};

pub const MOCK_MODELS: &[&str] = &["mock-v1", "mock-vision-v1", "mock-video-v1"];

#[derive(Debug, Default, Clone)]
pub struct MockProvider;

impl MockProvider {
    pub fn new() -> Self {
        Self
    }
}

struct MockTemplate {
    title: &'static str,
    target_model: &'static str,
    prompt_en: &'static str,
    prompt_zh: &'static str,
    negative_prompt: &'static str,
    subject: &'static str,
    style: &'static str,
    composition: &'static str,
    lighting: &'static str,
    color: &'static str,
    camera_motion: &'static str,
    quality: &'static str,
    material: &'static str,
    mood: &'static str,
    environment: &'static str,
    tags: &'static [&'static str],
    mj_flags: &'static str,
    sd_prefix: &'static str,
    sora_lead: &'static str,
    veo_lead: &'static str,
}

fn select_template(media_kind: MediaKind, style_bias: StyleBias) -> MockTemplate {
    match (media_kind, style_bias) {
        (MediaKind::Image, StyleBias::Photorealistic) => MockTemplate {
            title: "黄昏自然光建筑长廊写实摄影",
            target_model: "Midjourney v6.1 / Flux.1 Dev",
            prompt_en: "Editorial candid photograph captured during late golden hour along a rain-kissed modern architectural promenade, natural directional sunlight raking across fine textured stone and brushed glass facades, subtle atmospheric mist softening distant city depth, authentic micro-textures and natural tonal transitions, shot on Leica SL3 with 50mm f/1.4 Summilux lens, shallow depth of field with creamy optical bokeh, Kodak Portra 400 inspired film grain, balanced dynamic range, ultra-detailed realistic photography",
            prompt_zh: "黄昏金色时刻在雨后微湿的现代建筑长廊拍摄的纪实感写实摄影，低角度自然暖光侧逆掠过细腻石材与拉丝玻璃立面，远景城市层次融于柔和薄雾之中，真实材质肌理与自然色调过渡，徕卡 SL3 搭配 50mm f/1.4 定焦镜头拍摄，浅景深呈现奶油般光学散景，柯达 Portra 400 胶片质感与细腻颗粒，动态范围克制均衡，超精细真实光影",
            negative_prompt: "cartoon, anime, 3d render, plastic skin, over-saturated, artificial HDR, harsh flash, blurry subject, deformed anatomy, watermark, text overlay, low resolution, jpeg artifacts",
            subject: "现代建筑长廊与自然状态主体细节，表面肌理真实细腻",
            style: "杂志纪实写实摄影，胶片感自然调色",
            composition: "三分法中景构图，前景引导线延伸至浅景深背景",
            lighting: "黄昏侧逆自然暖光，柔和高光滚落与通透暗部细节",
            color: "低饱和暖琥珀与冷石板灰对比，自然真实还原",
            camera_motion: "静态定焦抓拍，50mm f/1.4 浅景深光学虚化",
            quality: "8K 级高解析细节，自然胶片颗粒，无数码锐化痕迹",
            material: "雨后微湿天然洞石、拉丝金属与通透建筑玻璃质感",
            mood: "克制、宁静、富有呼吸感的都市黄昏氛围",
            environment: "雨后微湿的现代极简建筑空间与城市远景",
            tags: &["写实摄影", "自然光", "50mm定焦", "胶片调色", "浅景深", "极简构图"],
            mj_flags: "--style raw --v 6.1 --stylize 180",
            sd_prefix: "masterpiece, raw photo, 50mm f/1.4, Kodak Portra 400, photorealistic,",
            sora_lead: "Slow subtle handheld camera breathing on a candid golden-hour architectural street scene,",
            veo_lead: "Naturalistic live-action 50mm lens shot with gentle wind motion and shimmering wet reflections,",
        },
        (MediaKind::Image, StyleBias::Anime) => MockTemplate {
            title: "晴空逆光剧场版二次元概念插画",
            target_model: "Niji v6 / Illustrious XL",
            prompt_en: "Exquisite high-detail anime key visual illustration, crisp delicate lineart with luminous painterly cel-shading, towering translucent cumulonimbus clouds glowing in late-afternoon sunlight above a quiet coastal hillside overlook, fluttering fabrics and drifting light motes in the breeze, intricate architectural railings and botanical foreground silhouettes, radiant rim lighting and subtle lens flare, vibrant cerulean sky contrasting warm peach-gold horizon, Makoto Shinkai and Kyoto Animation inspired cinematic anime aesthetic",
            prompt_zh: "高精度二次元动画主视觉概念插画，精致纤细的线稿搭配通透厚涂赛璐璐光影，午后逆光照亮高耸剔透的积雨云与静谧海滨坡道远景，微风拂动衣袂与空气中漂浮的细碎光尘，前景精细栏杆与植物剪影形成纵深层次，柔和轮廓高光与细腻镜头光晕，清透蔚蓝天空与暖桃金地平线交织，兼具剧场版动画光影张力与细腻笔触",
            negative_prompt: "photorealistic, 3d cgi, muddy colors, sketchy messy lines, bad hands, extra fingers, asymmetrical eyes, flat lighting, lowres, cropped frame, signature, watermark, UI elements",
            subject: "清新二次元视觉主体，精致线条与生动动态细节",
            style: "日系剧场版动画主视觉，通透赛璐璐融合细腻厚涂背景",
            composition: "广角仰拍留白构图，前景剪影衬托开阔天空纵深",
            lighting: "通透午后逆光，强轮廓边缘光与散射丁达尔光束",
            color: "蔚蓝、薄荷青与暖桃金高纯度清透撞色",
            camera_motion: "广角静态分镜视角，轻微纵深透视拉伸",
            quality: "精细线稿、手绘云层笔触、高分辨率动画原画质感",
            material: "轻盈飘动织物、半透明水彩云层与手绘金属栏杆纹理",
            mood: "清澈、治愈、带有一丝夏日怀旧诗意",
            environment: "海滨坡道、澄澈晴空与立体层次积雨云",
            tags: &["动漫插画", "赛璐璐光影", "日系主视觉", "逆光", "厚涂背景", "Niji"],
            mj_flags: "--niji 6 --stylize 300",
            sd_prefix: "masterpiece, best quality, anime key visual, intricate background, cel shading,",
            sora_lead: "2D theatrical anime animation with gentle wind rippling through fabrics, foliage, and drifting sunlit clouds,",
            veo_lead: "Japanese anime feature film scene with shimmering atmospheric light particles and delicate camera tilt,",
        },
        (MediaKind::Image, StyleBias::Render3d) => MockTemplate {
            title: "极简磨砂玻璃与金属 3D 光追工业渲染",
            target_model: "Midjourney v6.1 / Flux.1 Dev",
            prompt_en: "Minimalist luxury 3D product and spatial render crafted in Octane Render and Cinema 4D, sculptural matte anodized aluminum and frosted refractive glass geometry floating over a warm travertine stone plinth, physically accurate PBR materials with delicate micro-roughness and subtle subsurface scattering, soft studio softbox key light paired with crisp cool rim highlight, smooth global illumination bounce, clean architectural negative space, ultra-sharp ray-traced caustics and refined industrial design aesthetic",
            prompt_zh: "极简高端 3D 工业产品与空间渲染，Octane 与 Cinema 4D 光线追踪质感，雕塑感哑光阳极氧化铝与磨砂折射玻璃几何体悬浮于温润洞石底座之上，物理精确的 PBR 材质展现细腻微粗糙度与柔和次表面散射，影棚柔光箱主光叠加利落冷色轮廓光，柔和全局光照漫反射与清晰玻璃焦散，克制建筑感留白与现代工业设计美学",
            negative_prompt: "noisy render, low poly, jagged edges, flat shading, oversaturated neon, cluttered background, watercolor, sketchy strokes, motion blur, watermark, text, compression banding",
            subject: "雕塑感哑光金属与半透明磨砂玻璃几何造型",
            style: "现代工业设计 3D CGI 写实渲染，Octane/Blender Cycles 光追风",
            composition: "极简居中黄金比例构图，大面积干净留白突出材质形态",
            lighting: "影棚柔和顶面柔光箱主光 + 精准冷白边缘轮廓光",
            color: "高级中性灰、温润米白洞石与极淡冰蓝折射高光",
            camera_motion: "85mm 虚拟微距长焦无畸变视角，精准焦点控制",
            quality: "无噪点路径追踪、细腻玻璃焦散、极高建模精度",
            material: "阳极氧化哑光铝、半透明磨砂折射玻璃、多孔温润洞石 PBR 材质",
            mood: "克制、精密、先锋极简的科技工艺感",
            environment: "纯净影棚无影墙与极简建筑石材台面",
            tags: &["3D渲染", "Octane", "PBR材质", "极简工业设计", "光线追踪", "磨砂玻璃"],
            mj_flags: "--style raw --v 6.1 --stylize 220",
            sd_prefix: "masterpiece, octane render, unreal engine 5, cinema 4d, PBR materials, studio lighting,",
            sora_lead: "Smooth 3D motion-design turntable orbit showcasing refractive glass caustics and brushed metal reflections,",
            veo_lead: "Clean studio 3D CGI macro shot with slow sculptural rotation and shifting softbox specular highlights,",
        },
        (MediaKind::Image, StyleBias::Cinematic) => MockTemplate {
            title: "变形宽银幕青橙对比影视静帧画面",
            target_model: "Midjourney v6.1 / Sora / Veo",
            prompt_en: "Anamorphic widescreen cinema still frame, moody nocturnal architectural corridor infused with volumetric atmospheric haze and shafts of warm amber sodium light cutting through deep slate-blue shadows, solitary silhouette framed off-center for dramatic narrative tension, shot on ARRI Alexa 65 with Panavision anamorphic prime lens, subtle horizontal oval bokeh and delicate halation around practical light sources, refined teal-and-amber film color grading, rich 35mm film texture",
            prompt_zh: "变形宽银幕电影静帧画面，充满情绪张力的夜间建筑长廊弥漫着细腻体积薄雾，暖琥珀色实用光束刺破深青灰阴影，主体偏置构图强化电影叙事孤独感，ARRI Alexa 65 搭配潘那维申变形定焦镜头拍摄，呈现柔和椭圆散景与光源边缘轻微胶片晕影，高级青橙电影调色与真实 35mm 胶片颗粒质感",
            negative_prompt: "amateur snapshot, flat TV lighting, overexposed highlights, plastic CGI look, harsh digital sharpening, cluttered framing, subtitle text, letterbox bars, watermark, distorted perspective",
            subject: "具有电影叙事张力的场景主体与戏剧化光影轮廓",
            style: "好莱坞院线级变形宽银幕电影静帧",
            composition: "2.39:1 宽银幕偏置叙事构图，强纵深对称引导线",
            lighting: "高对比低照度电影布光，体积光束与实用光晕影",
            color: "克制青灰阴影与暖琥珀高光的电影级青橙调色",
            camera_motion: "ARRI 变形宽银幕定焦，椭圆散景与浅景深聚焦",
            quality: "35mm 电影胶片颗粒、丰富暗部宽容度、无数码塑料感",
            material: "湿润镜面混凝土、冷冽金属墙面与薄雾散射微粒质感",
            mood: "深邃、悬疑、充满电影工业级沉浸感与叙事留白",
            environment: "薄雾弥漫的夜间现代建筑空间与湿润反光地面",
            tags: &["影视静帧", "变形宽银幕", "电影调色", "体积光", "ARRI", "叙事构图"],
            mj_flags: "--style raw --v 6.1 --stylize 250",
            sd_prefix: "cinematic film still, ARRI Alexa 65, anamorphic lens, volumetric lighting, 35mm film grain,",
            sora_lead: "Slow deliberate anamorphic dolly-in through atmospheric haze with subtle volumetric light rays,",
            veo_lead: "Cinematic 24fps film shot on ARRI Alexa with smooth Steadicam tracking and moody practical lighting,",
        },
        (MediaKind::Video, StyleBias::Photorealistic) => MockTemplate {
            title: "自然光纪实跟拍动态镜头视频提示词",
            target_model: "Veo / Sora / Runway Gen-3",
            prompt_en: "Photorealistic live-action 24fps video sequence captured in soft late-afternoon natural light, smooth stabilized handheld tracking shot gliding gently alongside the subject across a richly textured urban street, subtle ambient wind moving hair and foliage, authentic sunlight shimmering across glass and wet pavement, natural optical depth-of-field rack focus from foreground details to main subject, realistic motion blur, Leica cinema prime lens look with organic film grain and balanced natural colors",
            prompt_zh: "柔和午后自然光下的 24fps 写实实拍视频镜头，稳定器平滑跟拍缓缓掠过质感丰富的城市街道与主体，微风轻拂发丝与植物细节，真实阳光在玻璃与微湿路面产生流动反光，焦平面从前景细节自然拉焦至主体，真实运动模糊与徕卡电影定焦光学质感，自然胶片颗粒与克制色彩还原",
            negative_prompt: "morphing artifacts, flickering textures, jittery camera, unnatural physics, cartoonish look, CGI plastic sheen, warped faces, sudden jump cuts, watermark, text overlay",
            subject: "自然运动中的实拍主体与细腻环境交互细节",
            style: "写实电影感实拍视频，自然纪录片光学风格",
            composition: "中近景动态构图，前景遮挡掠过增强空间层次",
            lighting: "柔和午后自然侧逆光，流动的高光反射与真实阴影",
            color: "自然真实肤色与克制胶片绿青暗部过渡",
            camera_motion: "平稳手持稳定器侧向跟拍 + 细腻前景到主体拉焦",
            quality: "24fps 真实快门运动模糊、帧间稳定无闪烁、高清质感",
            material: "微湿沥青路面、通透橱窗玻璃、自然织物与真实环境肌理",
            mood: "真实、细腻、富有生命力与临场呼吸感",
            environment: "自然光影流动的现代城市街道与建筑微景",
            tags: &["视频反推", "写实实拍", "稳定器跟拍", "自然光", "拉焦", "Veo"],
            mj_flags: "--style raw --v 6.1",
            sd_prefix: "photorealistic film frame, 35mm cinema lens, natural daylight, authentic motion blur,",
            sora_lead: "Continuous single-take photorealistic 24fps tracking shot in natural golden-hour light,",
            veo_lead: "Live-action stabilized camera glides smoothly forward with organic rack focus and realistic motion,",
        },
        (MediaKind::Video, StyleBias::Anime) => MockTemplate {
            title: "剧场版日系动画视差运镜分镜提示词",
            target_model: "Veo / Sora / Kling",
            prompt_en: "Fluid 2D theatrical anime film sequence with hand-drawn sakuga precision, graceful parallax camera pan sweeping across sunlit clouds and an elevated railway overlooking a sparkling harbor, lively wind animation rippling through garments, grass blades, and drifting sunlit light particles, crisp clean ink linework paired with luminous painterly cel-shading, expressive timing and gentle atmospheric bloom, seamless high-craft Japanese animation motion",
            prompt_zh: "剧场版高精度 2D 日系手绘动画流畅镜头，优雅的多层视差横摇镜头掠过晴空积雨云与俯瞰波光海港的高架铁道，微风细腻吹动衣摆、草叶与空中飘散的光斑粒子，利落干净的线条搭配通透赛璐璐厚涂光影，富有节奏感的动画张弛与柔和氛围光晕，帧间流畅稳定的作画质感",
            negative_prompt: "3d render, stiff tweening, frame flicker, inconsistent character model, blurry lineart, muddy shading, photorealistic textures, watermark, subtitles, UI overlay",
            subject: "动态发丝、衣摆与随风摇曳的动画场景主体",
            style: "高规格日系剧场版 2D 动画作画，通透赛璐璐光影",
            composition: "多层前景中景远景视差构图，宽银幕电影分镜感",
            lighting: "明澈日光逆光，云层透光与柔和氛围泛光",
            color: "高透蔚蓝、翡翠绿与暖白高光的清新动画色板",
            camera_motion: "平滑视差横摇接缓慢推镜，节奏舒缓流畅",
            quality: "稳定流畅作画、清晰线稿无形变、无闪烁伪影",
            material: "轻薄织物褶皱、波光海面反光与手绘赛璐璐色块质感",
            mood: "明亮、诗意、充满青春悸动与夏日通透感",
            environment: "海滨高架铁道、微风草坡与立体流动云海",
            tags: &["视频反推", "二次元动画", "剧场版作画", "视差运镜", "赛璐璐", "Sora"],
            mj_flags: "--niji 6 --stylize 280",
            sd_prefix: "anime film frame, theatrical sakuga, cel shading, sunlit clouds, crisp lineart,",
            sora_lead: "Theatrical 2D Japanese anime sequence with rich multi-plane parallax pan and wind-swept motion,",
            veo_lead: "Hand-drawn anime cinematography featuring smooth sweeping camera motion and glowing atmospheric particles,",
        },
        (MediaKind::Video, StyleBias::Render3d) => MockTemplate {
            title: "3D 动态产品光影环绕与材质演变视频提示词",
            target_model: "Sora / Veo / Runway Gen-3",
            prompt_en: "Ultra-clean 3D CGI motion design showcase rendered in Octane style, precision motorized orbital camera slowly circling a translucent frosted-glass and brushed-titanium architectural artifact suspended in a minimalist studio space, shifting softbox reflections gliding silkily across beveled edges, physically accurate caustics and micro-specular glints evolving smoothly in real time, silky stability with zero geometry warping, luxury tech commercial aesthetic",
            prompt_zh: "极简高端 3D CGI 动态视觉展示，精密电动摇臂环绕镜头缓缓绕行悬浮于极简影棚空间内的磨砂玻璃与拉丝钛金属雕塑造型，柔光箱反射沿着精密倒角丝滑流动，物理真实的玻璃焦散与微观高光随镜位平滑演变，极高帧间稳定性无任何几何形变，先锋科技品牌广告级质感",
            negative_prompt: "warping geometry, melting edges, noisy path tracing, flicker, low-poly artifacts, chaotic camera shake, harsh cheap neon, watermark, text, compression artifacts",
            subject: "精密倒角磨砂玻璃与拉丝金属 3D 核心造型",
            style: "旗舰科技广告级 3D CGI 动态设计与物理光追渲染",
            composition: "居中对称雕塑构图，大面积纯净极简影棚空间",
            lighting: "流动影棚柔光带主光 + 精准冷白边缘轮廓反射",
            color: "极简银灰、冷白高光与淡青玻璃折射层次",
            camera_motion: "匀速精密环绕推轨运镜，焦点始终紧锁核心倒角",
            quality: "无噪点全局光照、物理焦散稳定、丝滑连贯无变形",
            material: "拉丝钛金属、半透明磨砂光学玻璃与细腻亚光石材表面",
            mood: "冷静、高级、未来工业美学与极致工艺质感",
            environment: "极简无影棚空间与柔和反射石材地面",
            tags: &["视频反推", "3D动态视觉", "环绕运镜", "PBR光追", "工业设计", "Sora"],
            mj_flags: "--style raw --v 6.1 --stylize 200",
            sd_prefix: "3d CGI commercial frame, octane render, frosted glass, brushed titanium, studio rim lighting,",
            sora_lead: "Precision motorized orbital 3D CGI showcase with silky reflections gliding across frosted glass and titanium,",
            veo_lead: "Luxury minimalist 3D product film with slow seamless orbit, physically accurate caustics, and zero distortion,",
        },
        (MediaKind::Video, StyleBias::Cinematic) => MockTemplate {
            title: "变形宽银幕推轨调度电影级长镜头视频提示词",
            target_model: "Sora / Veo / Runway Gen-3",
            prompt_en: "Atmospheric anamorphic widescreen cinema sequence shot on ARRI Alexa 65, slow deliberate dolly-in advancing through a mist-veiled architectural space as shafts of warm amber volumetric light pierce cool teal-slate shadows, subtle dust motes drifting across the beam, smooth Steadicam transition revealing dramatic depth and glossy wet-floor reflections, authentic 24fps cinematic cadence with organic anamorphic lens flare, refined film grain and theatrical soundstage gravitas",
            prompt_zh: "ARRI Alexa 65 拍摄的变形宽银幕电影级长镜头，克制而富有压迫感的缓慢推轨镜头穿过薄雾笼罩的宏伟建筑空间，暖琥珀色体积光柱划破深青灰阴影，细微尘埃在光束中缓缓浮游，平稳斯坦尼康过渡展现纵深层次与湿润地面的镜面倒影，真实 24fps 电影节奏与柔和变形镜头光斑，高级胶片颗粒与影院级视听氛围",
            negative_prompt: "shaky amateur handheld, artificial speed ramp, flickering shadows, morphing architecture, oversaturated colors, cheap CGI look, subtitles, black letterbox borders, watermark",
            subject: "光影纵深中的电影场景主体与戏剧化动态光束",
            style: "好莱坞院线级变形宽银幕影视实拍美学",
            composition: "2.39:1 宽银幕强纵深对称引导，低机位凸显空间尺度",
            lighting: "戏剧化明暗对比、体积丁达尔光束与暖色实用光源",
            color: "电影级青橙调色，深沉青灰暗部与温润琥珀高光",
            camera_motion: "缓慢沉稳推轨前进（Dolly-in）接柔和斯坦尼康环移",
            quality: "24fps 影院帧率、真实光学晕影与 35mm 胶片颗粒",
            material: "湿润倒影地面、粗糙清水混凝土墙体与空中悬浮微尘质感",
            mood: "宏大、克制、富有史诗感与电影叙事张力",
            environment: "雾气流动的夜间建筑长廊与镜面反光湿润地面",
            tags: &["视频反推", "电影运镜", "Dolly推轨", "变形宽银幕", "体积光", "青橙调色"],
            mj_flags: "--style raw --v 6.1 --stylize 240",
            sd_prefix: "anamorphic cinema frame, ARRI Alexa 65, volumetric light shafts, teal and amber grading,",
            sora_lead: "Slow deliberate anamorphic dolly-in through mist-veiled architecture with volumetric amber light beams,",
            veo_lead: "24fps theatrical film sequence with steady Steadicam push-in, subtle lens halation, and dramatic depth,",
        },
    }
}

fn compute_aspect_ratio_tag(width: Option<u32>, height: Option<u32>) -> &'static str {
    let (Some(w), Some(h)) = (width, height) else {
        return "16:9";
    };
    if w == 0 || h == 0 {
        return "16:9";
    }
    let ratio = f64::from(w) / f64::from(h);
    if (ratio - 1.0).abs() < 0.08 {
        "1:1"
    } else if (ratio - 16.0 / 9.0).abs() < 0.14 {
        "16:9"
    } else if (ratio - 9.0 / 16.0).abs() < 0.10 {
        "9:16"
    } else if (ratio - 4.0 / 3.0).abs() < 0.10 {
        "4:3"
    } else if (ratio - 3.0 / 4.0).abs() < 0.10 {
        "3:4"
    } else if (ratio - 3.0 / 2.0).abs() < 0.10 {
        "3:2"
    } else if (ratio - 2.0 / 3.0).abs() < 0.10 {
        "2:3"
    } else if ratio > 2.0 {
        "21:9"
    } else if ratio > 1.0 {
        "16:9"
    } else {
        "9:16"
    }
}

fn clean_filename_hint(filename: Option<&str>) -> Option<String> {
    let raw = filename?.trim();
    if raw.is_empty() {
        return None;
    }
    let stem = raw
        .rsplit_once('.')
        .map(|(head, _)| head)
        .unwrap_or(raw)
        .replace(['_', '-'], " ");
    let compact: String = stem.split_whitespace().collect::<Vec<_>>().join(" ");
    let lower = compact.to_ascii_lowercase();
    if compact.chars().count() < 2
        || lower.starts_with("img")
        || lower.starts_with("vid")
        || lower.starts_with("image")
        || lower.starts_with("video")
        || lower.starts_with("screenshot")
        || lower.starts_with("clipboard")
        || compact.chars().all(|c| c.is_ascii_hexdigit() || c == ' ')
    {
        return None;
    }
    Some(compact.chars().take(28).collect())
}

fn build_refined_mock(input: &ProviderReverseInput) -> ProviderRawOutput {
    let refine = input
        .refine_context
        .as_ref()
        .expect("build_refined_mock requires refine_context");
    let prev = &refine.previous;
    let inst = refine.instruction.trim();

    let prompt_en = format!(
        "{}, refined creative direction emphasizing: {}",
        prev.prompt_en.trim().trim_end_matches('.'),
        inst
    );
    let prompt_zh = format!(
        "{}；【精修强化】：{}",
        prev.prompt_zh.trim().trim_end_matches('。'),
        inst
    );

    let mut structured_tags = prev.structured_tags.clone();
    structured_tags.quality = Some(match &structured_tags.quality {
        Some(existing) if !existing.trim().is_empty() => format!("{existing}；精修重点：{inst}"),
        _ => format!("精修重点：{inst}"),
    });
    structured_tags.style = Some(match &structured_tags.style {
        Some(existing) if !existing.trim().is_empty() => format!("{existing}（已按指令迭代优化）"),
        _ => "迭代精修风格".to_string(),
    });

    let target_presets = ReverseTargetPresets {
        midjourney: Some(match &prev.target_presets.midjourney {
            Some(mj) => format!("{mj}, refined emphasis: {inst}"),
            None => prompt_en.clone(),
        }),
        stable_diffusion: Some(match &prev.target_presets.stable_diffusion {
            Some(sd) => format!("{sd}, ({inst}:1.2)"),
            None => prompt_en.clone(),
        }),
        sora: Some(match &prev.target_presets.sora {
            Some(s) => format!("{s} Refined direction: {inst}."),
            None => prompt_en.clone(),
        }),
        veo: Some(match &prev.target_presets.veo {
            Some(v) => format!("{v} Refined visual emphasis: {inst}."),
            None => prompt_en.clone(),
        }),
    };

    let mut tags = prev.tags.clone();
    if !tags.iter().any(|t| t == "精修迭代") {
        tags.push("精修迭代".to_string());
    }
    tags.truncate(12);

    let title = if prev.title.contains("精修") {
        prev.title.clone()
    } else {
        format!("{} · 精修版", prev.title)
    };

    let model_used = if input.model.trim().is_empty() {
        "mock-v1".to_string()
    } else {
        input.model.clone()
    };

    ProviderRawOutput {
        parsed: ParsedReverseOutput {
            title,
            target_model: prev.target_model.clone(),
            prompt_en,
            prompt_zh,
            negative_prompt: prev.negative_prompt.clone(),
            structured_tags,
            target_presets,
            tags,
        },
        model_used,
        notice: Some(format!(
            "当前为本地 Mock 精修模式：已基于原结果融入精修指令「{}」。配置真实模型 Key 后可获得深度语义重写。",
            inst
        )),
    }
}

impl ReverseProvider for MockProvider {
    fn kind(&self) -> ProviderKind {
        ProviderKind::Mock
    }

    fn reverse<'a>(
        &'a self,
        ctx: &'a ProviderCallContext,
        input: &'a ProviderReverseInput,
    ) -> BoxFuture<'a, AppResult<ProviderRawOutput>> {
        Box::pin(async move {
            if ctx.cancel.is_cancelled() {
                return Err(AppError::cancelled());
            }

            if input.refine_context.is_some() {
                return Ok(build_refined_mock(input));
            }

            let tpl = select_template(input.media_kind, input.style_bias);
            let aspect = compute_aspect_ratio_tag(input.width, input.height);
            let trimmed_notes = input
                .notes
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty());

            let duration_clause_en = match (input.media_kind, input.duration_sec) {
                (MediaKind::Video, Some(dur)) if dur > 0.0 => {
                    format!(", paced naturally for a {:.0}-second continuous shot", dur.round())
                }
                _ => String::new(),
            };
            let duration_clause_zh = match (input.media_kind, input.duration_sec) {
                (MediaKind::Video, Some(dur)) if dur > 0.0 => {
                    format!("，适配约 {:.0} 秒的连贯镜头节奏", dur.round())
                }
                _ => String::new(),
            };

            let notes_clause_en = trimmed_notes
                .map(|n| format!(", emphasizing: {n}"))
                .unwrap_or_default();
            let notes_clause_zh = trimmed_notes
                .map(|n| format!("；并重点体现：{n}"))
                .unwrap_or_default();

            let prompt_en = format!("{}{}{}", tpl.prompt_en, duration_clause_en, notes_clause_en);
            let prompt_zh = format!("{}{}{}", tpl.prompt_zh, duration_clause_zh, notes_clause_zh);

            let title = match clean_filename_hint(input.original_filename.as_deref()) {
                Some(hint) => format!("{} · {}", tpl.title, hint),
                None => tpl.title.to_string(),
            };

            let subject = match trimmed_notes {
                Some(n) => format!("{}（补充方向：{}）", tpl.subject, n),
                None => tpl.subject.to_string(),
            };

            let structured_tags = ReverseStructuredTags {
                subject: Some(subject),
                style: Some(tpl.style.to_string()),
                composition: Some(tpl.composition.to_string()),
                lighting: Some(tpl.lighting.to_string()),
                color: Some(tpl.color.to_string()),
                camera_motion: Some(tpl.camera_motion.to_string()),
                quality: Some(tpl.quality.to_string()),
                material: Some(tpl.material.to_string()),
                mood: Some(tpl.mood.to_string()),
                environment: Some(tpl.environment.to_string()),
            };

            let target_presets = ReverseTargetPresets {
                midjourney: Some(format!(
                    "{} --ar {} {} --no text, watermark, blur",
                    prompt_en, aspect, tpl.mj_flags
                )),
                stable_diffusion: Some(format!("{} {}", tpl.sd_prefix, prompt_en)),
                sora: Some(format!(
                    "{} {}. Clean temporal consistency, aspect ratio {}.",
                    tpl.sora_lead, prompt_en, aspect
                )),
                veo: Some(format!(
                    "{} {}. Smooth natural motion, crisp detail, {} framing.",
                    tpl.veo_lead, prompt_en, aspect
                )),
            };

            let mut tags: Vec<String> = tpl.tags.iter().map(|s| (*s).to_string()).collect();
            tags.push(match input.media_kind {
                MediaKind::Image => "图像提示词".to_string(),
                MediaKind::Video => "视频提示词".to_string(),
            });
            tags.push("Mock演示".to_string());

            let model_used = if input.model.trim().is_empty() {
                "mock-v1".to_string()
            } else {
                input.model.clone()
            };

            Ok(ProviderRawOutput {
                parsed: ParsedReverseOutput {
                    title,
                    target_model: tpl.target_model.to_string(),
                    prompt_en,
                    prompt_zh,
                    negative_prompt: tpl.negative_prompt.to_string(),
                    structured_tags,
                    target_presets,
                    tags,
                },
                model_used,
                notice: Some(
                    "当前使用本地离线 Mock 演示引擎生成结果（零网络、零费用）。可在「设置」中配置 Gemini / OpenAI 兼容 / Claude 接口启用真实多模态反推。"
                        .to_string(),
                ),
            })
        })
    }

    fn organize<'a>(
        &'a self,
        ctx: &'a ProviderCallContext,
        input: &'a ProviderOrganizeInput,
    ) -> BoxFuture<'a, AppResult<ProviderOrganizeOutput>> {
        Box::pin(async move {
            if ctx.cancel.is_cancelled() {
                return Err(AppError::cancelled());
            }

            let result = build_mock_organize_result(input);
            let model_used = if input.model.trim().is_empty() {
                "mock-v1".to_string()
            } else {
                input.model.clone()
            };

            Ok(ProviderOrganizeOutput {
                result,
                model_used,
                notice: Some(
                    "已使用本地离线 Mock 引擎完成智能归类与摘要（零网络、零费用）。支持一键撤销或切换真实模型重新整理。"
                        .to_string(),
                ),
            })
        })
    }

    fn generate_board_schema<'a>(
        &'a self,
        ctx: &'a ProviderCallContext,
        input: &'a ProviderBoardSchemaInput,
    ) -> BoxFuture<'a, AppResult<ProviderBoardSchemaOutput>> {
        Box::pin(async move {
            if ctx.cancel.is_cancelled() {
                return Err(AppError::cancelled());
            }

            let schema = build_mock_board_schema(&input.prompt);
            let model_used = if input.model.trim().is_empty() {
                "mock-v1".to_string()
            } else {
                input.model.clone()
            };

            Ok(ProviderBoardSchemaOutput {
                schema,
                model_used,
                notice: Some(
                    "当前使用本地离线 Mock 引擎生成 DIY 面板结构（零网络、零费用）。可在预览中微调字段后一键创建，或切换真实模型生成。"
                        .to_string(),
                ),
            })
        })
    }

    fn generate_board_map<'a>(
        &'a self,
        ctx: &'a ProviderCallContext,
        input: &'a ProviderBoardMapInput,
    ) -> BoxFuture<'a, AppResult<ProviderBoardMapOutput>> {
        Box::pin(async move {
            if ctx.cancel.is_cancelled() {
                return Err(AppError::cancelled());
            }

            let mut draft = build_mock_board_map(input);
            enrich_map_draft_existing_item_hints(&mut draft, &input.existing_items);

            let model_used = if input.model.trim().is_empty() {
                "mock-v1".to_string()
            } else {
                input.model.clone()
            };

            Ok(ProviderBoardMapOutput {
                draft,
                model_used,
                notice: Some(
                    "当前使用本地离线 Mock 引擎生成系列导图骨架（零网络、零费用，仅预览不直接落库）。确认后将一键应用并自动排版。"
                        .to_string(),
                ),
            })
        })
    }

    fn test_connection<'a>(
        &'a self,
        ctx: &'a ProviderCallContext,
        model_override: Option<&'a str>,
    ) -> BoxFuture<'a, AppResult<ProviderTestResult>> {
        Box::pin(async move {
            let started = Instant::now();
            let model = model_override
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(&ctx.config.default_model)
                .to_string();

            Ok(ProviderTestResult {
                provider_id: ctx.config.id.clone(),
                provider_kind: ProviderKind::Mock,
                model,
                ok: true,
                latency_ms: started.elapsed().as_millis().max(1) as u64,
                message: "内置 Mock 演示引擎就绪（离线零配置可用）。".to_string(),
                details: Some("支持图片、视频与精修演示模式，无需 API Key 与网络访问。".to_string()),
            })
        })
    }

    fn list_models<'a>(
        &'a self,
        ctx: &'a ProviderCallContext,
    ) -> BoxFuture<'a, AppResult<ProviderModelListResult>> {
        Box::pin(async move {
            Ok(ProviderModelListResult {
                provider_id: ctx.config.id.clone(),
                models: MOCK_MODELS.iter().map(|s| (*s).to_string()).collect(),
                from_remote: false,
                notice: Some("内置离线 Mock 演示模型列表。".to_string()),
            })
        })
    }
}

fn build_mock_organize_result(input: &ProviderOrganizeInput) -> OrganizeResult {
    let item = &input.item;
    let combined_text = format!(
        "{} {} {} {} {}",
        item.title,
        item.content,
        item.source_url.as_deref().unwrap_or(""),
        item.link_metadata
            .as_ref()
            .and_then(|m| m.title.as_deref())
            .unwrap_or(""),
        item.link_metadata
            .as_ref()
            .and_then(|m| m.description.as_deref())
            .unwrap_or("")
    );
    let lower = combined_text.to_ascii_lowercase();

    let (preferred_category, suggested_kind, default_tags): (&str, KnowledgeItemKind, &[&str]) =
        if item.kind == KnowledgeItemKind::Prompt
            || lower.contains("midjourney")
            || lower.contains("prompt")
            || lower.contains("sora")
            || lower.contains("stable diffusion")
            || lower.contains("提示词")
            || lower.contains("反推")
        {
            (
                "AI 提示词",
                KnowledgeItemKind::Prompt,
                &["AI提示词", "反推灵感", "视觉生成", "可复用模板"],
            )
        } else if lower.contains("rust")
            || lower.contains("tauri")
            || lower.contains("typescript")
            || lower.contains("react")
            || lower.contains("sqlite")
            || lower.contains("github")
            || lower.contains("api")
            || lower.contains("代码")
            || lower.contains("架构")
            || lower.contains("开发")
        {
            (
                "技术与开发",
                if item.source_url.is_some() {
                    KnowledgeItemKind::Link
                } else {
                    KnowledgeItemKind::Note
                },
                &["技术开发", "工程实践", "架构笔记", "工具链"],
            )
        } else if item.kind == KnowledgeItemKind::Image
            || item.kind == KnowledgeItemKind::Video
            || lower.contains("设计")
            || lower.contains("配色")
            || lower.contains("光影")
            || lower.contains("构图")
            || lower.contains("ui")
            || lower.contains("figma")
        {
            (
                "视觉与设计",
                if item.kind == KnowledgeItemKind::Video {
                    KnowledgeItemKind::Video
                } else if !item.media.is_empty() {
                    KnowledgeItemKind::Image
                } else {
                    item.kind
                },
                &["视觉设计", "美学参考", "光影构图", "灵感素材"],
            )
        } else if lower.contains("产品")
            || lower.contains("需求")
            || lower.contains("点子")
            || lower.contains("增长")
            || lower.contains("商业")
            || lower.contains("工作流")
        {
            (
                "产品与点子",
                KnowledgeItemKind::Note,
                &["产品思考", "灵感点子", "工作流", "需求拆解"],
            )
        } else if lower.contains("书摘")
            || lower.contains("学习")
            || lower.contains("笔记")
            || lower.contains("论文")
            || lower.contains("总结")
        {
            (
                "学习摘录",
                item.kind,
                &["学习摘录", "知识沉淀", "核心观点", "复盘"],
            )
        } else if item.kind == KnowledgeItemKind::Link || item.source_url.is_some() {
            (
                "文章与工具",
                KnowledgeItemKind::Link,
                &["精选链接", "工具资源", "延伸阅读", "收藏夹"],
            )
        } else {
            (
                "随想待办",
                item.kind,
                &["灵感速记", "待办整理", "日常思考", "知识库"],
            )
        };

    let category_name =
        resolve_existing_category_name(Some(preferred_category), &input.existing_categories);

    // Derive crisp Chinese title (preserve existing non-empty user title unless `overwrite_title` is true)
    let title = if !input.overwrite_title && !item.title.trim().is_empty() {
        item.title.trim().to_string()
    } else if let Some(meta_title) = item
        .link_metadata
        .as_ref()
        .and_then(|m| m.title.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        truncate_zh(meta_title, 24)
    } else if !item.content.trim().is_empty() {
        let first_line = item
            .content
            .trim()
            .split(['\n', '。', '！', '？'])
            .next()
            .unwrap_or("")
            .trim();
        if first_line.is_empty() {
            format!("{}记录", category_name)
        } else {
            truncate_zh(first_line, 24)
        }
    } else if !item.media.is_empty() {
        format!("{}视觉参考素材", category_name)
    } else if !item.title.trim().is_empty() {
        format!("{} · {}", category_name, truncate_zh(item.title.trim(), 16))
    } else {
        format!("{}速记", category_name)
    };

    // Build concise Chinese summary (never fabricates details outside source material)
    let summary_source = item
        .link_metadata
        .as_ref()
        .and_then(|m| m.description.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            let trimmed = item.content.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        });

    let base_summary = match summary_source {
        Some(src) => {
            let compact: String = src.split_whitespace().collect::<Vec<_>>().join(" ");
            format!("归类至「{}」：{}", category_name, truncate_zh(&compact, 88))
        }
        None => format!(
            "已归类至「{}」的{}条目，便于后续检索与复用。",
            category_name,
            match suggested_kind {
                KnowledgeItemKind::Image => "图片",
                KnowledgeItemKind::Video => "视频",
                KnowledgeItemKind::Link => "链接",
                KnowledgeItemKind::Prompt => "提示词",
                KnowledgeItemKind::Mixed => "混合",
                KnowledgeItemKind::Note => "速记",
            }
        ),
    };

    let summary = match input
        .instruction
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(inst) => format!("{}（整理偏好：{}）", base_summary, truncate_zh(inst, 24)),
        None => base_summary,
    };

    // Select 3-6 tags prioritizing reuse from `existing_tags`
    let mut tags: Vec<String> = Vec::new();
    for existing in &input.existing_tags {
        let ex_trimmed = existing.trim();
        if ex_trimmed.is_empty() {
            continue;
        }
        if combined_text
            .to_ascii_lowercase()
            .contains(&ex_trimmed.to_ascii_lowercase())
            && !tags.iter().any(|t| t.eq_ignore_ascii_case(ex_trimmed))
        {
            tags.push(ex_trimmed.to_string());
        }
        if tags.len() >= 3 {
            break;
        }
    }
    for &dt in default_tags {
        let canonical = input
            .existing_tags
            .iter()
            .find(|e| e.eq_ignore_ascii_case(dt))
            .cloned()
            .unwrap_or_else(|| dt.to_string());
        if !tags.iter().any(|t| t.eq_ignore_ascii_case(&canonical)) {
            tags.push(canonical);
        }
        if tags.len() >= 4 {
            break;
        }
    }

    OrganizeResult {
        title,
        summary,
        category_name,
        tags,
        suggested_kind,
    }
}

fn truncate_zh(input: &str, max_chars: usize) -> String {
    let count = input.chars().count();
    if count <= max_chars {
        input.to_string()
    } else {
        let head: String = input.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{head}…")
    }
}

fn opt(value: &str, label: &str, color: &str) -> BoardSelectOption {
    BoardSelectOption {
        value: value.to_string(),
        label: label.to_string(),
        color: color.to_string(),
    }
}

fn make_field(
    id: &str,
    name: &str,
    field_type: BoardFieldType,
    sort_order: i32,
    show_on_card: bool,
) -> BoardFieldDef {
    BoardFieldDef {
        id: id.to_string(),
        name: name.to_string(),
        field_type,
        options: Vec::new(),
        is_primary_status: false,
        is_primary_counter: false,
        counter_unit: None,
        counter_max: None,
        rating_max: None,
        placeholder: None,
        show_on_card,
        sort_order,
    }
}

fn fv(pairs: &[(&str, Value)]) -> HashMap<String, Value> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), v.clone()))
        .collect()
}

fn mock_sample_item(
    title: impl Into<String>,
    subtitle: impl Into<String>,
    summary: impl Into<String>,
    field_values: HashMap<String, Value>,
    tags: Vec<String>,
) -> GeneratedBoardSampleItem {
    GeneratedBoardSampleItem {
        title: title.into(),
        subtitle: Some(subtitle.into()),
        summary: Some(summary.into()),
        field_values,
        tags,
    }
}

#[allow(clippy::too_many_arguments)]
fn mock_map_item(
    temp_id: &str,
    title: impl Into<String>,
    subtitle: impl Into<String>,
    summary: impl Into<String>,
    field_values: HashMap<String, Value>,
    tags: Vec<String>,
    group_temp_id: Option<&str>,
    order_index: i32,
) -> GeneratedBoardMapItemNode {
    GeneratedBoardMapItemNode {
        temp_id: temp_id.to_string(),
        existing_item_id: None,
        title: title.into(),
        subtitle: Some(subtitle.into()),
        summary: Some(summary.into()),
        field_values: if field_values.is_empty() {
            None
        } else {
            Some(field_values)
        },
        tags: if tags.is_empty() { None } else { Some(tags) },
        group_temp_id: group_temp_id.map(ToString::to_string),
        order_index: Some(order_index),
    }
}

fn mock_map_edge(
    source_temp_id: &str,
    target_temp_id: &str,
    edge_type: BoardMapEdgeType,
    label: &str,
) -> GeneratedBoardMapEdge {
    GeneratedBoardMapEdge {
        source_temp_id: source_temp_id.to_string(),
        target_temp_id: target_temp_id.to_string(),
        edge_type,
        label: Some(label.to_string()),
    }
}

fn build_mock_board_schema(prompt: &str) -> GeneratedBoardSchema {
    let trimmed = prompt.trim();
    let lower = trimmed.to_ascii_lowercase();

    if trimmed.contains("咖啡")
        || trimmed.contains("手冲")
        || lower.contains("coffee")
        || lower.contains("espresso")
    {
        let mut status = make_field("status", "品鉴状态", BoardFieldType::Select, 0, true);
        status.is_primary_status = true;
        status.options = vec![
            opt("wishlist", "想试", "#64748b"),
            opt("brewing", "在喝", "#f59e0b"),
            opt("finished", "已喝完", "#10b981"),
            opt("repurchase", "必回购", "#ec4899"),
        ];

        let mut brew_count = make_field("brew_count", "冲煮杯数", BoardFieldType::Counter, 1, true);
        brew_count.is_primary_counter = true;
        brew_count.counter_unit = Some("杯".to_string());

        let mut rating = make_field("rating", "个人评分", BoardFieldType::Rating, 2, true);
        rating.rating_max = Some(5);

        let mut roast = make_field("roast_level", "烘焙度", BoardFieldType::Select, 3, true);
        roast.options = vec![
            opt("light", "浅烘", "#f59e0b"),
            opt("medium", "中烘", "#d97706"),
            opt("dark", "深烘", "#78350f"),
        ];

        let mut flavors = make_field("flavors", "风味调性", BoardFieldType::Multiselect, 4, true);
        flavors.options = vec![
            opt("floral", "花香", "#ec4899"),
            opt("citrus", "柑橘", "#f59e0b"),
            opt("berry", "莓果", "#8b5cf6"),
            opt("nutty", "坚果可可", "#b45309"),
            opt("tea", "茶感", "#10b981"),
        ];

        let mut origin = make_field("origin", "产地与处理法", BoardFieldType::Text, 5, false);
        origin.placeholder = Some("如：埃塞俄比亚 耶加雪菲 水洗".to_string());
        let roast_date = make_field("roast_date", "烘焙日期", BoardFieldType::Date, 6, false);
        let recipe = make_field("brew_notes", "冲煮参数与风味笔记", BoardFieldType::Textarea, 7, false);
        let shop_url = make_field("shop_url", "购买链接", BoardFieldType::Url, 8, false);

        return GeneratedBoardSchema {
            name: "手冲咖啡豆品鉴录".to_string(),
            description: "系统记录单品咖啡豆的产地处理法、烘焙度、冲煮参数、风味笔记与复购偏好。"
                .to_string(),
            icon: "Coffee".to_string(),
            color: "#d97706".to_string(),
            default_view: BoardViewMode::Cards,
            fields: vec![
                status, brew_count, rating, roast, flavors, origin, roast_date, recipe, shop_url,
            ],
            sample_items: vec![
                mock_sample_item(
                    "埃塞俄比亚 · 耶加雪菲 沃卡",
                    "浅烘 · 水洗处理",
                    "干香茉莉花与白桃感鲜明，入口酸质明亮干净，尾韵带蜂蜜甜感。",
                    fv(&[
                        ("status", json!("brewing")),
                        ("brew_count", json!(5)),
                        ("rating", json!(5)),
                        ("roast_level", json!("light")),
                        ("flavors", json!(["floral", "citrus", "tea"])),
                        ("origin", json!("埃塞俄比亚 耶加雪菲 水洗")),
                        ("roast_date", json!("2026-03-18")),
                        ("brew_notes", json!("V60 92℃ 15g 粉水比 1:15，三段注水 2 分 10 秒。")),
                        ("shop_url", json!("https://example.com/coffee/yirgacheffe")),
                    ]),
                    vec!["浅烘".to_string(), "花香调".to_string()],
                ),
                mock_sample_item(
                    "巴拿马 · 翡翠庄园 绿标瑰夏",
                    "浅烘 · 日晒处理",
                    "极具辨识度的佛手柑与橙花香气，层次饱满丝滑，降温后甜感更突出。",
                    fv(&[
                        ("status", json!("repurchase")),
                        ("brew_count", json!(3)),
                        ("rating", json!(5)),
                        ("roast_level", json!("light")),
                        ("flavors", json!(["floral", "berry", "citrus"])),
                        ("origin", json!("巴拿马 波奎特 日晒")),
                        ("roast_date", json!("2026-03-02")),
                        ("brew_notes", json!("折纸滤杯 91℃ 粉水比 1:16，慢速中心注水。")),
                    ]),
                    vec!["瑰夏".to_string(), "高分豆".to_string()],
                ),
                mock_sample_item(
                    "哥伦比亚 · 慧兰 粉红波旁",
                    "中浅烘 · 厌氧水洗",
                    "酸甜平衡，带有红柚与焦糖余韵，日常手冲容错率极高。",
                    fv(&[
                        ("status", json!("wishlist")),
                        ("brew_count", json!(0)),
                        ("rating", json!(4)),
                        ("roast_level", json!("medium")),
                        ("flavors", json!(["berry", "nutty"])),
                        ("origin", json!("哥伦比亚 慧兰 厌氧水洗")),
                    ]),
                    vec!["日常口粮".to_string()],
                ),
            ],
        };
    }

    if trimmed.contains("电影")
        || trimmed.contains("观影")
        || trimmed.contains("影单")
        || lower.contains("movie")
        || lower.contains("film")
    {
        let mut status = make_field("status", "观影状态", BoardFieldType::Select, 0, true);
        status.is_primary_status = true;
        status.options = vec![
            opt("want", "想看", "#64748b"),
            opt("watching", "在看", "#f59e0b"),
            opt("watched", "已看", "#10b981"),
            opt("rewatch", "值得重刷", "#8b5cf6"),
        ];

        let mut watch_count = make_field("watch_count", "观看次数", BoardFieldType::Counter, 1, true);
        watch_count.is_primary_counter = true;
        watch_count.counter_unit = Some("次".to_string());

        let mut rating = make_field("rating", "个人评分", BoardFieldType::Rating, 2, true);
        rating.rating_max = Some(10);

        let mut genre = make_field("genre", "影片题材", BoardFieldType::Multiselect, 3, true);
        genre.options = vec![
            opt("scifi", "科幻", "#0ea5e9"),
            opt("fantasy", "奇幻", "#8b5cf6"),
            opt("drama", "剧情", "#10b981"),
            opt("thriller", "悬疑", "#f59e0b"),
        ];

        let director = make_field("director", "导演", BoardFieldType::Text, 4, true);
        let watched_date = make_field("watched_date", "观影日期", BoardFieldType::Date, 5, false);
        let review = make_field("review", "影评短记", BoardFieldType::Textarea, 6, false);
        let ref_url = make_field("ref_url", "资料链接", BoardFieldType::Url, 7, false);

        return GeneratedBoardSchema {
            name: "私人观影档案馆".to_string(),
            description: "沉淀想看片单、观影进度、重刷次数与系列宇宙观影脉络。".to_string(),
            icon: "Film".to_string(),
            color: "#6366f1".to_string(),
            default_view: BoardViewMode::Cards,
            fields: vec![
                status, watch_count, rating, genre, director, watched_date, review, ref_url,
            ],
            sample_items: vec![
                mock_sample_item(
                    "指环王：护戒使者",
                    "2001 · 史诗奇幻开篇",
                    "恢弘的实景摄影与霍华德·肖配乐共同铸就奇幻电影里程碑。",
                    fv(&[
                        ("status", json!("watched")),
                        ("watch_count", json!(3)),
                        ("rating", json!(9.5)),
                        ("genre", json!(["fantasy", "drama"])),
                        ("director", json!("彼得·杰克逊")),
                        ("watched_date", json!("2026-01-12")),
                        ("ref_url", json!("https://www.imdb.com/title/tt0120737/")),
                    ]),
                    vec!["中土世界".to_string(), "加长版".to_string()],
                ),
                mock_sample_item(
                    "星际穿越",
                    "2014 · 硬核科幻",
                    "相对论时间膨胀与父女情感交织，配乐极具感染力。",
                    fv(&[
                        ("status", json!("rewatch")),
                        ("watch_count", json!(2)),
                        ("rating", json!(9.5)),
                        ("genre", json!(["scifi", "drama"])),
                        ("director", json!("克里斯托弗·诺兰")),
                    ]),
                    vec!["科幻".to_string(), "IMAX".to_string()],
                ),
            ],
        };
    }

    if trimmed.contains("书")
        || trimmed.contains("阅读")
        || lower.contains("book")
        || lower.contains("reading")
    {
        let mut status = make_field("status", "阅读状态", BoardFieldType::Select, 0, true);
        status.is_primary_status = true;
        status.options = vec![
            opt("to_read", "想读", "#64748b"),
            opt("reading", "在读", "#0ea5e9"),
            opt("finished", "已读完", "#10b981"),
        ];

        let mut pages = make_field("pages_read", "已读页数", BoardFieldType::Counter, 1, true);
        pages.is_primary_counter = true;
        pages.counter_unit = Some("页".to_string());

        let mut rating = make_field("rating", "推荐指数", BoardFieldType::Rating, 2, true);
        rating.rating_max = Some(5);

        let mut category = make_field("category", "书籍分类", BoardFieldType::Multiselect, 3, true);
        category.options = vec![
            opt("scifi", "科幻小说", "#6366f1"),
            opt("history", "历史社科", "#f59e0b"),
            opt("tech", "技术与设计", "#0ea5e9"),
            opt("essay", "随笔散文", "#10b981"),
        ];

        let author = make_field("author", "作者", BoardFieldType::Text, 4, true);
        let finish_date = make_field("finish_date", "读完日期", BoardFieldType::Date, 5, false);
        let notes = make_field("highlights", "书摘与感悟", BoardFieldType::Textarea, 6, false);
        let book_url = make_field("book_url", "豆瓣/购书链接", BoardFieldType::Url, 7, false);

        return GeneratedBoardSchema {
            name: "深度阅读书单".to_string(),
            description: "跟踪在读书籍页数进度、书摘笔记与同系列著作阅读顺序。".to_string(),
            icon: "BookOpen".to_string(),
            color: "#10b981".to_string(),
            default_view: BoardViewMode::Cards,
            fields: vec![
                status, pages, rating, category, author, finish_date, notes, book_url,
            ],
            sample_items: vec![
                mock_sample_item(
                    "三体：地球往事",
                    "三体三部曲 · 第一部",
                    "以红岸基地与纳米飞刃揭开地球文明与三体文明首次接触的序幕。",
                    fv(&[
                        ("status", json!("finished")),
                        ("pages_read", json!(302)),
                        ("rating", json!(5)),
                        ("category", json!(["scifi"])),
                        ("author", json!("刘慈欣")),
                        ("finish_date", json!("2026-02-20")),
                    ]),
                    vec!["硬科幻".to_string(), "三体".to_string()],
                ),
                mock_sample_item(
                    "设计心理学",
                    "日常的设计",
                    "从示能、意符与反馈原则重新审视产品交互设计。",
                    fv(&[
                        ("status", json!("reading")),
                        ("pages_read", json!(128)),
                        ("rating", json!(5)),
                        ("category", json!(["tech"])),
                        ("author", json!("唐·诺曼")),
                    ]),
                    vec!["产品设计".to_string()],
                ),
            ],
        };
    }

    if trimmed.contains("游戏")
        || trimmed.contains("通关")
        || lower.contains("game")
        || lower.contains("steam")
    {
        let mut status = make_field("status", "游玩状态", BoardFieldType::Select, 0, true);
        status.is_primary_status = true;
        status.options = vec![
            opt("backlog", "待玩", "#64748b"),
            opt("playing", "在玩", "#0ea5e9"),
            opt("completed", "已通关", "#10b981"),
            opt("platinum", "全成就", "#f59e0b"),
        ];

        let mut hours = make_field("play_hours", "游玩时长", BoardFieldType::Counter, 1, true);
        hours.is_primary_counter = true;
        hours.counter_unit = Some("小时".to_string());

        let mut rating = make_field("rating", "个人评分", BoardFieldType::Rating, 2, true);
        rating.rating_max = Some(10);

        let mut platforms = make_field("platforms", "游玩平台", BoardFieldType::Multiselect, 3, true);
        platforms.options = vec![
            opt("pc", "PC / Steam", "#0ea5e9"),
            opt("ps5", "PS5", "#6366f1"),
            opt("switch", "Switch", "#ef4444"),
        ];

        let genre = make_field("genre", "游戏类型", BoardFieldType::Text, 4, true);
        let clear_date = make_field("clear_date", "通关日期", BoardFieldType::Date, 5, false);
        let notes = make_field("review", "游玩心得", BoardFieldType::Textarea, 6, false);
        let store_url = make_field("store_url", "商店页链接", BoardFieldType::Url, 7, false);

        return GeneratedBoardSchema {
            name: "游戏通关与白金库".to_string(),
            description: "管理多平台待玩库、游玩时长、全成就里程碑与系列游玩顺序。".to_string(),
            icon: "Gamepad2".to_string(),
            color: "#8b5cf6".to_string(),
            default_view: BoardViewMode::Cards,
            fields: vec![
                status, hours, rating, platforms, genre, clear_date, notes, store_url,
            ],
            sample_items: vec![
                mock_sample_item(
                    "艾尔登法环",
                    "开放世界动作 RPG",
                    "交界地自由探索体验与箱庭迷宫设计结合的集大成之作。",
                    fv(&[
                        ("status", json!("completed")),
                        ("play_hours", json!(112)),
                        ("rating", json!(9.5)),
                        ("platforms", json!(["pc"])),
                        ("genre", json!("动作 RPG")),
                        ("clear_date", json!("2026-01-25")),
                    ]),
                    vec!["魂系".to_string(), "开放世界".to_string()],
                ),
                mock_sample_item(
                    "塞尔达传说：旷野之息",
                    "开放世界冒险",
                    "物理化学引擎驱动的极致探索自由度。",
                    fv(&[
                        ("status", json!("platinum")),
                        ("play_hours", json!(145)),
                        ("rating", json!(10)),
                        ("platforms", json!(["switch"])),
                        ("genre", json!("冒险解谜")),
                    ]),
                    vec!["任天堂".to_string(), "神作".to_string()],
                ),
            ],
        };
    }

    // Generic tailored DIY board schema derived from user prompt
    let topic = extract_short_topic(trimmed, "自定义记录");
    let mut status = make_field("status", "当前状态", BoardFieldType::Select, 0, true);
    status.is_primary_status = true;
    status.options = vec![
        opt("planned", "计划中", "#64748b"),
        opt("in_progress", "进行中", "#f59e0b"),
        opt("completed", "已完成", "#10b981"),
        opt("favorite", "长期珍藏", "#8b5cf6"),
    ];

    let mut count = make_field("progress_count", "累计次数", BoardFieldType::Counter, 1, true);
    count.is_primary_counter = true;
    count.counter_unit = Some("次".to_string());

    let mut rating = make_field("rating", "个人评分", BoardFieldType::Rating, 2, true);
    rating.rating_max = Some(5);

    let mut tags_multi = make_field("highlights", "特色标签", BoardFieldType::Multiselect, 3, true);
    tags_multi.options = vec![
        opt("recommended", "强烈推荐", "#10b981"),
        opt("classic", "经典必收", "#6366f1"),
        opt("revisit", "值得复盘", "#f59e0b"),
    ];

    let category_text = make_field("category_note", "细分方向", BoardFieldType::Text, 4, true);
    let record_date = make_field("record_date", "记录日期", BoardFieldType::Date, 5, false);
    let notes = make_field("notes", "详细笔记", BoardFieldType::Textarea, 6, false);
    let ref_url = make_field("reference_url", "参考链接", BoardFieldType::Url, 7, false);

    GeneratedBoardSchema {
        name: format!("{topic} · 专属面板"),
        description: format!(
            "围绕「{}」打造的 DIY 记录面板，支持进度统计、多维筛选与系列导图整理。",
            truncate_zh(trimmed, 42)
        ),
        icon: "Sparkles".to_string(),
        color: "#6366f1".to_string(),
        default_view: BoardViewMode::Cards,
        fields: vec![
            status,
            count,
            rating,
            tags_multi,
            category_text,
            record_date,
            notes,
            ref_url,
        ],
        sample_items: vec![
            mock_sample_item(
                format!("{topic} · 示例条目 A"),
                "核心精选",
                format!("用于演示「{topic}」面板的卡片外显字段、主状态切换与计数器体验。"),
                fv(&[
                    ("status", json!("in_progress")),
                    ("progress_count", json!(2)),
                    ("rating", json!(5)),
                    ("highlights", json!(["recommended"])),
                    ("category_note", json!("核心主线")),
                    ("record_date", json!("2026-03-20")),
                    ("reference_url", json!("https://example.com/origicue-demo")),
                ]),
                vec![topic.clone(), "示例".to_string()],
            ),
            mock_sample_item(
                format!("{topic} · 示例条目 B"),
                "待探索清单",
                "可自由编辑或删除示例条目，并随时在面板设置中增删自定义字段。",
                fv(&[
                    ("status", json!("planned")),
                    ("progress_count", json!(0)),
                    ("rating", json!(4)),
                    ("highlights", json!(["classic"])),
                    ("category_note", json!("延伸参考")),
                ]),
                vec!["待探索".to_string()],
            ),
        ],
    }
}

fn default_item_field_values_for_board(
    fields: &[BoardFieldDef],
    prefer_first_status: bool,
) -> HashMap<String, Value> {
    let mut map = HashMap::new();
    if let Some(status_field) = fields
        .iter()
        .find(|f| f.is_primary_status && f.field_type == BoardFieldType::Select)
    {
        if let Some(opt) = if prefer_first_status {
            status_field.options.first()
        } else {
            status_field.options.last().or_else(|| status_field.options.first())
        } {
            map.insert(status_field.id.clone(), Value::String(opt.value.clone()));
        }
    }
    if let Some(counter_field) = fields
        .iter()
        .find(|f| f.is_primary_counter && f.field_type == BoardFieldType::Counter)
    {
        map.insert(counter_field.id.clone(), json!(0));
    }
    map
}

fn build_mock_board_map(input: &ProviderBoardMapInput) -> GeneratedBoardMapDraft {
    let trimmed = input.prompt.trim();
    let lower = trimmed.to_ascii_lowercase();
    let fields = &input.board.summary.fields;
    let default_fv = default_item_field_values_for_board(fields, true);

    if trimmed.contains("指环王")
        || trimmed.contains("魔戒")
        || trimmed.contains("霍比特人")
        || trimmed.contains("中土")
        || lower.contains("lotr")
        || lower.contains("lord of the rings")
        || lower.contains("hobbit")
    {
        return GeneratedBoardMapDraft {
            name: "中土世界观影路线图".to_string(),
            description: "梳理霍比特人前传与指环王正传三部曲的时间线与推荐观影顺序。".to_string(),
            direction: BoardMapDirection::Lr,
            groups: vec![
                GeneratedBoardMapGroup {
                    temp_id: "grp-hobbit".to_string(),
                    label: "前传 · 霍比特人三部曲".to_string(),
                    color: Some("#f59e0b".to_string()),
                },
                GeneratedBoardMapGroup {
                    temp_id: "grp-lotr".to_string(),
                    label: "正传 · 指环王三部曲".to_string(),
                    color: Some("#10b981".to_string()),
                },
            ],
            items: vec![
                mock_map_item(
                    "item-hobbit-1",
                    "霍比特人：意外之旅",
                    "2012 · 前传第一部",
                    "比尔博随矮人小队踏上收复孤山的冒险，并在地底洞穴偶得至尊魔戒。",
                    default_fv.clone(),
                    vec!["中土世界".to_string(), "前传".to_string()],
                    Some("grp-hobbit"),
                    1,
                ),
                mock_map_item(
                    "item-hobbit-2",
                    "霍比特人：史矛革之战",
                    "2013 · 前传第二部",
                    "远征队穿越幽暗密林与长湖镇，直面盘踞孤山的巨龙史矛革。",
                    default_fv.clone(),
                    vec!["中土世界".to_string(), "前传".to_string()],
                    Some("grp-hobbit"),
                    2,
                ),
                mock_map_item(
                    "item-hobbit-3",
                    "霍比特人：五军之战",
                    "2014 · 前传完结篇",
                    "孤山脚下各方势力爆发五军大战，也为后续魔戒危机埋下伏笔。",
                    default_fv.clone(),
                    vec!["中土世界".to_string(), "前传".to_string()],
                    Some("grp-hobbit"),
                    3,
                ),
                mock_map_item(
                    "item-lotr-1",
                    "指环王：护戒使者",
                    "2001 · 正传第一部",
                    "弗罗多继承魔戒，九人护戒小队从瑞文戴尔启程奔赴末日火山。",
                    default_fv.clone(),
                    vec!["中土世界".to_string(), "正传".to_string()],
                    Some("grp-lotr"),
                    4,
                ),
                mock_map_item(
                    "item-lotr-2",
                    "指环王：双塔奇兵",
                    "2002 · 正传第二部",
                    "护戒小队兵分三路，圣盔谷保卫战打响中土全面反击。",
                    default_fv.clone(),
                    vec!["中土世界".to_string(), "正传".to_string()],
                    Some("grp-lotr"),
                    5,
                ),
                mock_map_item(
                    "item-lotr-3",
                    "指环王：王者无敌",
                    "2003 · 正传完结篇",
                    "佩兰诺平原决战与末日火山终局，为第三纪元画上史诗句点。",
                    default_fv,
                    vec!["中土世界".to_string(), "正传".to_string()],
                    Some("grp-lotr"),
                    6,
                ),
            ],
            notes: vec![GeneratedBoardMapNoteNode {
                temp_id: "note-lotr-tip".to_string(),
                label: "观影顺序建议".to_string(),
                note_text: "首次入坑推荐按上映顺序先看《指环王》正传三部曲，再补《霍比特人》前传；重刷可按故事时间线从左到右连看加长版。".to_string(),
                color: Some("#fef3c7".to_string()),
                group_temp_id: None,
            }],
            edges: vec![
                mock_map_edge("item-hobbit-1", "item-hobbit-2", BoardMapEdgeType::Sequel, "正统续集"),
                mock_map_edge("item-hobbit-2", "item-hobbit-3", BoardMapEdgeType::Sequel, "正统续集"),
                mock_map_edge("item-hobbit-3", "item-lotr-1", BoardMapEdgeType::Order, "时间线衔接（60年后）"),
                mock_map_edge("item-lotr-1", "item-lotr-2", BoardMapEdgeType::Sequel, "正统续集"),
                mock_map_edge("item-lotr-2", "item-lotr-3", BoardMapEdgeType::Sequel, "终章续集"),
            ],
        };
    }

    if trimmed.contains("漫威")
        || trimmed.contains("复仇者")
        || lower.contains("marvel")
        || lower.contains("mcu")
    {
        return GeneratedBoardMapDraft {
            name: "漫威无限传奇核心路线图".to_string(),
            description: "精选 MCU 无限传奇主线必看节点，按阶段串联起源与终局之战。".to_string(),
            direction: BoardMapDirection::Lr,
            groups: vec![
                GeneratedBoardMapGroup {
                    temp_id: "grp-mcu-1".to_string(),
                    label: "第一阶段 · 英雄集结".to_string(),
                    color: Some("#ef4444".to_string()),
                },
                GeneratedBoardMapGroup {
                    temp_id: "grp-mcu-3".to_string(),
                    label: "第三阶段 · 无限终局".to_string(),
                    color: Some("#8b5cf6".to_string()),
                },
            ],
            items: vec![
                mock_map_item(
                    "item-ironman",
                    "钢铁侠",
                    "2008 · 宇宙开篇",
                    "托尼·斯塔克打造马克战甲，正式拉开漫威电影宇宙序幕。",
                    default_fv.clone(),
                    vec!["MCU".to_string(), "起源".to_string()],
                    Some("grp-mcu-1"),
                    1,
                ),
                mock_map_item(
                    "item-avengers1",
                    "复仇者联盟",
                    "2012 · 初代集结",
                    "纽约之战促使六位初代复仇者首次并肩作战。",
                    default_fv.clone(),
                    vec!["MCU".to_string(), "集结".to_string()],
                    Some("grp-mcu-1"),
                    2,
                ),
                mock_map_item(
                    "item-civilwar",
                    "美国队长3：内战",
                    "2016 · 阵营分裂",
                    "索科维亚协议引发复联内部分歧，也为无限战争埋下隐患。",
                    default_fv.clone(),
                    vec!["MCU".to_string(), "转折点".to_string()],
                    Some("grp-mcu-3"),
                    3,
                ),
                mock_map_item(
                    "item-infinity",
                    "复仇者联盟3：无限战争",
                    "2018 · 灭霸降临",
                    "灭霸集齐六颗无限宝石，宇宙半数生命化为灰烬。",
                    default_fv.clone(),
                    vec!["MCU".to_string(), "高潮".to_string()],
                    Some("grp-mcu-3"),
                    4,
                ),
                mock_map_item(
                    "item-endgame",
                    "复仇者联盟4：终局之战",
                    "2019 · 十年终章",
                    "穿越时间劫持宝石，终局之战为无限传奇画上句号。",
                    default_fv,
                    vec!["MCU".to_string(), "终章".to_string()],
                    Some("grp-mcu-3"),
                    5,
                ),
            ],
            notes: vec![GeneratedBoardMapNoteNode {
                temp_id: "note-mcu-tip".to_string(),
                label: "补片建议".to_string(),
                note_text: "若想补充宇宙观背景，可在《复联3》前穿插观看《银河护卫队》与《雷神3》。".to_string(),
                color: Some("#dbeafe".to_string()),
                group_temp_id: None,
            }],
            edges: vec![
                mock_map_edge("item-ironman", "item-avengers1", BoardMapEdgeType::Order, "推荐顺序"),
                mock_map_edge("item-avengers1", "item-civilwar", BoardMapEdgeType::Order, "主线推进"),
                mock_map_edge("item-civilwar", "item-infinity", BoardMapEdgeType::Order, "前情铺垫"),
                mock_map_edge("item-infinity", "item-endgame", BoardMapEdgeType::Sequel, "直接续集"),
            ],
        };
    }

    build_generic_mock_board_map(trimmed, &default_fv)
}

fn build_generic_mock_board_map(
    prompt: &str,
    default_fv: &HashMap<String, Value>,
) -> GeneratedBoardMapDraft {
    let topic = extract_short_topic(prompt, "精选系列");
    GeneratedBoardMapDraft {
        name: format!("{topic} · 系列导图"),
        description: format!(
            "根据「{}」自动梳理的阶段分组、核心作品节点与推荐体验顺序。",
            truncate_zh(prompt, 40)
        ),
        direction: BoardMapDirection::Lr,
        groups: vec![
            GeneratedBoardMapGroup {
                temp_id: "grp-main".to_string(),
                label: format!("第一阶段 · {topic}核心主线"),
                color: Some("#6366f1".to_string()),
            },
            GeneratedBoardMapGroup {
                temp_id: "grp-extend".to_string(),
                label: "第二阶段 · 深化与衍生".to_string(),
                color: Some("#10b981".to_string()),
            },
        ],
        items: vec![
            mock_map_item(
                "item-1",
                format!("{topic}：启程篇"),
                "推荐入门起点",
                format!("建立「{topic}」核心设定与世界观基调的首部作品。"),
                default_fv.clone(),
                vec![topic.clone(), "入门必看".to_string()],
                Some("grp-main"),
                1,
            ),
            mock_map_item(
                "item-2",
                format!("{topic}：进阶篇"),
                "核心主线续作",
                "承接前作冲突并全面展开关键人物与世界观脉络。",
                default_fv.clone(),
                vec![topic.clone(), "核心主线".to_string()],
                Some("grp-main"),
                2,
            ),
            mock_map_item(
                "item-3",
                format!("{topic}：终章篇"),
                "主线收束高潮",
                "回收全系列伏笔，完成情感与主题的最终升华。",
                default_fv.clone(),
                vec![topic.clone(), "完结篇".to_string()],
                Some("grp-extend"),
                3,
            ),
            mock_map_item(
                "item-4",
                format!("{topic}：外传番外"),
                "同世界观衍生",
                "从配角或支线视角补全世界观细节，建议主线完成后体验。",
                default_fv.clone(),
                vec![topic, "衍生外传".to_string()],
                Some("grp-extend"),
                4,
            ),
        ],
        notes: vec![GeneratedBoardMapNoteNode {
            temp_id: "note-guide".to_string(),
            label: "体验贴士".to_string(),
            note_text: "建议按箭头方向从左向右依次体验主线，再结合兴趣补完衍生外传；所有节点均可在画布中自由编辑与连线。".to_string(),
            color: Some("#fef3c7".to_string()),
            group_temp_id: None,
        }],
        edges: vec![
            mock_map_edge("item-1", "item-2", BoardMapEdgeType::Sequel, "正统续集"),
            mock_map_edge("item-2", "item-3", BoardMapEdgeType::Sequel, "主线完结"),
            mock_map_edge("item-2", "item-4", BoardMapEdgeType::Spinoff, "衍生外传"),
        ],
    }
}

fn extract_short_topic(prompt: &str, fallback: &str) -> String {
    let cleaned = prompt
        .trim()
        .trim_start_matches("帮我")
        .trim_start_matches("请帮我")
        .trim_start_matches("生成一个")
        .trim_start_matches("生成")
        .trim_start_matches("做一个")
        .trim_start_matches("设计一个")
        .trim_start_matches("创建一个")
        .trim_start_matches("整理")
        .trim();
    let first = cleaned
        .split(['，', ',', '。', '.', '；', ';', '\n', '、'])
        .next()
        .unwrap_or(cleaned)
        .trim();
    if first.is_empty() {
        fallback.to_string()
    } else {
        truncate_zh(first, 14)
    }
}
