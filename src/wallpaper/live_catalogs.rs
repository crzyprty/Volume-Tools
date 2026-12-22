use super::catalogs::{asset, catalog};
use super::{
    ARCHIVE_SOURCE, NASA_EARTH_SOURCE, URL_PROVIDER, WIKIMEDIA_PROVIDER, WallpaperProviderChoice,
};

// Public videos hosted by each source. Each set offers multiple distinct clips
// so that Next and automatic playback can stay with the chosen provider.
pub(super) const PROVIDERS: [WallpaperProviderChoice; 21] = {
    use WallpaperProviderChoice::{Automatic, Catalog, Manual};
    [
        Automatic(0),
        Automatic(WIKIMEDIA_PROVIDER),
        Automatic(NASA_EARTH_SOURCE as u32),
        Automatic(ARCHIVE_SOURCE as u32),
        Catalog(&catalog(115, "Backiee", &[
            asset("Misty Forest Waterfall", &[3, 7, 13],
                "https://backiee.com/static/wallpapers/live_wallpapers/original/10033.mp4"),
            asset("Crimson Sunset Over a Japanese Pagoda", &[4, 9, 14],
                "https://backiee.com/static/wallpapers/live_wallpapers/original/10003.mp4"),
            asset("Midnight Ocean from Above", &[8, 10],
                "https://backiee.com/static/wallpapers/live_wallpapers/original/10024.mp4"),
            asset("Neon Muscle Car", &[5, 9, 41],
                "https://backiee.com/static/wallpapers/live_wallpapers/original/10232.mp4"),
            asset("Neon Grid Sunset", &[6, 14, 18, 41],
                "https://backiee.com/static/wallpapers/live_wallpapers/original/10021.mp4"),
        ])),
        Catalog(&catalog(110, "Coverr", &[
            asset("Soaring Above Clouds and Mountains", &[3, 11],
                "https://cdn.coverr.co/videos/coverr-soaring-above-the-clouds-and-mountains/1080p.mp4"),
            asset("Valley at Golden Hour", &[3, 11, 14],
                "https://cdn.coverr.co/videos/coverr-beautiful-valley-at-golden-hour-3055/1080p.mp4"),
            asset("Mountain Road", &[3, 5, 11],
                "https://cdn.coverr.co/videos/coverr-curvy-mountain-road-9336/1080p.mp4"),
            asset("Sunset Valley", &[3, 11, 14],
                "https://cdn.coverr.co/videos/coverr-beautiful-sunset-valley-2850/1080p.mp4"),
        ])),
        Catalog(&catalog(100, "DesktopHut", &[
            asset("Misty Mountain Rain", &[3, 7, 11],
                "https://media.desktophut.com/files/DsR0NygLd7-misty-mountain-rain-live-wallpaper.mp4"),
            asset("Autumn Mountain Sunset", &[3, 11, 14],
                "https://media.desktophut.com/files/NvSZVmGrTu-autumn-mountain-sunset-live-wallpaper.mp4"),
            asset("Phantom Blade Zero Soul", &[2, 4, 6],
                "https://media.desktophut.com/files/SOARKswCv6-phantom-blade-zero-soul-live-wallpaper.mp4"),
            asset("Neon City Corvette", &[5, 9, 41],
                "https://media.desktophut.com/files/AoH1gqSzQi-neon-city-corvette-live-wallpaper.mp4"),
            asset("White Silk Samurai", &[2, 4],
                "https://media.desktophut.com/files/4gtIrayuON-white-silk-samurai-live-wallpaper.mp4"),
        ])),
        Catalog(&catalog(122, "DVIDS", &[
            asset("Champney Falls Trail Stream", &[3, 7, 13],
                "https://d34w7g4gy10iej.cloudfront.net/video/2602/DOD_111532681/DOD_111532681.mp4")
                .credited("Marc J. Sanchez / U.S. Forest Service"),
            asset("Stanislaus National Forest Stream", &[3, 7],
                "https://d34w7g4gy10iej.cloudfront.net/video/2512/DOD_111415604/DOD_111415604.mp4")
                .credited("Paul Wade / U.S. Forest Service"),
            asset("Land and Sea Views", &[3, 8],
                "https://d34w7g4gy10iej.cloudfront.net/video/1206/DOD_100407924/DOD_100407924-720x406-800k.mp4")
                .credited("U.S. Navy"),
        ])),
        Catalog(&catalog(117, "ESA Hubble", &[
            asset("Hubble Space Telescope Showcase", &[6, 10, 18],
                "https://cdn.esahubble.org/archives/videos/hd_1080p25_screen/heic2017a.mp4"),
            asset("Zooming In on the Crab Nebula", &[6, 10, 18],
                "https://cdn.esahubble.org/archives/videos/hd_1080p25_screen/heic1614a.mp4")
                .credited("ESA/Hubble, Digitized Sky Survey, Nick Risinger (skysurvey.org). Music: Johan Monell"),
            asset("Pan Across the Bubble Nebula", &[6, 10, 18],
                "https://cdn.esahubble.org/archives/videos/hd_1080p25_screen/heic1608c.mp4")
                .credited("ESA/Hubble. Music: Johan B. Monell"),
        ])),
        Catalog(&catalog(116, "ESO", &[
            asset("Where the Extremely Large Telescope Will Be", &[3, 10],
                "https://upload.wikimedia.org/wikipedia/commons/3/3e/Where_the_E-ELT_will_be.webm")
                .credited("ESO"),
            asset("Space Telescope Mirror Turntables", &[6, 10, 18],
                "https://upload.wikimedia.org/wikipedia/commons/0/0e/Roman_and_Hubble_Space_Telescope_Mirror_Comparison_Turntables_%28SVS15072_-_Hubble_Turntable_4k%29.webm")
                .credited("NASA/GSFC"),
            asset("Webb and Hubble Primary Mirrors", &[6, 10, 14, 18],
                "https://upload.wikimedia.org/wikipedia/commons/f/fe/Primary_Mirror_Size_Comparison_Between_Webb_and_Hubble.webm")
                .credited("NASA/STSCI"),
        ])),
        Catalog(&catalog(113, "Free Nature Stock", &[
            asset("Rugged Ocean Coast", &[3, 8],
                "https://cdn.freenaturestock.com/videos/freenaturestock-rugged-ocean-coast.mp4"),
            asset("Rain Drops on a Leaf", &[7, 18],
                "https://cdn.freenaturestock.com/videos/freenaturestock-rain-drops-leaf.mp4"),
            asset("Red Sunset", &[14],
                "https://cdn.freenaturestock.com/videos/freenaturestock-red-sunset.mp4"),
            asset("Milky Way Through the Clouds", &[10],
                "https://cdn.freenaturestock.com/videos/freenaturestock-milky-way-through-clouds.mp4"),
            asset("Leaves Before a Waterfall", &[7, 13],
                "https://cdn.freenaturestock.com/videos/freenaturestock-leaves-dancing-waterfall.mp4"),
            asset("Tall Pine Forest", &[3, 7],
                "https://cdn.freenaturestock.com/videos/freenaturestock-tall-pine-tree-forest.mp4"),
        ])),
        Catalog(&catalog(104, "LiveWallpapers4Free", &[
            asset("Misty River", &[3, 7],
                "https://livewallpapers4free.com/download/53396/"),
            asset("Coastal Road and Summer by the Sea", &[3, 8, 21],
                "https://livewallpapers4free.com/download/52988/"),
            asset("Cascade Hidden Paradise", &[3, 7, 13],
                "https://livewallpapers4free.com/download/52136/"),
            asset("Quiet Sky Before Sunrise", &[3, 10, 14],
                "https://livewallpapers4free.com/download/51516/"),
            asset("Golden Silence of the Peaks", &[3, 11, 14],
                "https://livewallpapers4free.com/download/49825/"),
        ])),
        Catalog(&catalog(109, "Mixkit", &[
            asset("Meadow in the Sun", &[3, 7],
                "https://assets.mixkit.co/videos/40657/40657-1080.mp4"),
            asset("Waterfall Landscape", &[3, 7, 13],
                "https://assets.mixkit.co/videos/572/572-1080.mp4"),
            asset("Raft on a Slow River", &[3, 7],
                "https://assets.mixkit.co/videos/1218/1218-1080.mp4"),
            asset("Tranquil Forest", &[3, 7],
                "https://assets.mixkit.co/videos/50847/50847-1080.mp4"),
            asset("Flight over a Canyon", &[3, 11],
                "https://assets.mixkit.co/videos/41401/41401-1080.mp4"),
        ])),
        Catalog(&catalog(105, "MoeWalls", &[
            asset("Anime Girl Black Void", &[4, 18],
                "https://moewalls.com/wp-content/uploads/preview/2026/anime-girl-black-void-preview.webm"),
            asset("Soul Sanguine Blade", &[2, 4],
                "https://moewalls.com/wp-content/uploads/preview/2026/soul-sanguine-blade-phantom-blade-zero-preview.webm"),
            asset("Aurora Snowy Village", &[3, 10, 15],
                "https://moewalls.com/wp-content/uploads/preview/2026/aurora-snowy-village-infinity-nikki-preview.webm"),
            asset("Astronaut in Stardust Galaxy", &[6, 10],
                "https://moewalls.com/wp-content/uploads/preview/2026/astronaut-swimming-in-stardust-galaxy-preview.webm"),
            asset("Minimalist Desert Sunset", &[3, 14, 18, 28],
                "https://moewalls.com/wp-content/uploads/preview/2026/minimalist-desert-sunset-preview.webm"),
        ])),
        Catalog(&catalog(101, "MotionBGS", &[
            asset("Mountain Landscape in Autumn", &[3, 7, 11],
                "https://motionbgs.com/dl/hd/758/"),
            asset("Winter Loneliness", &[3, 15],
                "https://motionbgs.com/dl/4k/10537/"),
            asset("Sakura Blade Elegance", &[4],
                "https://motionbgs.com/dl/4k/10365/"),
            asset("Midnight Charm", &[4, 10],
                "https://motionbgs.com/dl/4k/10486/"),
        ])),
        Catalog(&catalog(120, "National Park Service", &[
            asset("Clouds Over the Grand Canyon", &[3, 11],
                "https://www.nps.gov/nps-audiovideo/audiovideo/144a7dfb-be84-4037-9e0e-6e1983ddab231080p.mp4"),
            asset("Total Cloud Inversion", &[3, 11],
                "https://www.nps.gov/nps-audiovideo/audiovideo/049d3565-8694-4964-a6cf-c6871f1992411080p.mp4"),
            asset("Bright Angel Trail Sunset", &[3, 14],
                "https://www.nps.gov/nps-audiovideo/audiovideo/ff959cde-0c9e-4a25-83c5-7a6bf9e113dd1080p.mp4"),
            asset("Winter Storm at Yaki Point", &[3, 11, 15],
                "https://www.nps.gov/nps-audiovideo/audiovideo/1087279e-d7f9-4e5b-ac38-96dfb56bade51080p.mp4"),
        ])),
        Catalog(&catalog(118, "NOAA Ocean Exploration", &[
            asset("Deep-Sea Octopus", &[8, 12],
                "https://oceanexplorer.noaa.gov/wp-content/uploads/2024/07/ex1202-octopus.mp4")
                .credited("NOAA Ocean Exploration"),
            asset("Penguin Bank Octopus", &[8, 12],
                "https://oceanexplorer.noaa.gov/wp-content/uploads/2026/10/ex2502-dive04-0323-pinnoctopus_1920x1080.mp4")
                .credited("NOAA Ocean Exploration, 2025 Beyond the Blue"),
            asset("Jellyfish off Cape Hatteras", &[8, 12],
                "https://oceanexplorer.noaa.gov/wp-content/uploads/2018/07/jelly-1280x720-1.mp4")
                .credited("NOAA Ocean Exploration, Windows to the Deep 2018"),
            asset("Jellyfish in Mona Canyon", &[8, 12],
                "https://oceanexplorer.noaa.gov/wp-content/uploads/2021/03/ex1502-jelly1.mp4")
                .credited("NOAA Ocean Exploration, Océano Profundo 2015"),
        ])),
        Catalog(&catalog(121, "NSF NOIRLab", &[
            asset("Gemini North Dome Time-lapses", &[9, 10],
                "https://storage.noirlab.edu/media/archives/videos/hd_1080_screen/gemini_demo_real_goebel.mp4")
                .credited("International Gemini Observatory/NOIRLab/NSF/AURA/S. Goebel"),
            asset("Gemini North Laser", &[6, 10],
                "https://storage.noirlab.edu/media/archives/videos/hd_1080_screen/gemini_laser_tl_2016.mp4")
                .credited("International Gemini Observatory/NOIRLab/NSF/AURA/J. Pollard"),
            asset("Zoom In on NGC 5394", &[6, 10, 18],
                "https://storage.noirlab.edu/media/archives/videos/hd_1080_screen/noirlab1912a.mp4")
                .credited("International Gemini Observatory/NOIRLab/NSF/AURA"),
        ])),
        Catalog(&catalog(106, "WallpaperWaifu", &[
            asset("Beyond That Ocean Lies Freedom", &[4, 8],
                "https://wallpaperwaifu.com/wp-content/uploads/preview/2026/beyond-that-ocean-lies-freedom-preview.webm"),
            asset("Silhouette Link", &[2, 4],
                "https://wallpaperwaifu.com/wp-content/uploads/preview/2026/silhouette-link-the-legend-of-zelda-preview.webm"),
            asset("Aurora Over Lake", &[3, 10, 11],
                "https://wallpaperwaifu.com/wp-content/uploads/preview/2026/aurora-over-lake-preview.webm"),
            asset("Cyberpunk Alley Rain", &[6, 9, 41],
                "https://wallpaperwaifu.com/wp-content/uploads/preview/2026/cyberpunk-alley-rain-preview.webm"),
            asset("Great Wave", &[4, 8, 18],
                "https://wallpaperwaifu.com/wp-content/uploads/preview/2026/great-wave-preview.webm"),
        ])),
        Catalog(&catalog(103, "WallsFlow", &[
            asset("Midnight Meadow", &[3, 7, 10],
                "https://play.wallsflow.com/files/2026-11/4e9ee7ccd2_midnight-meadow-wallsflow-com.mp4"),
            asset("Tree of the Eternal Night", &[3, 7, 10],
                "https://play.wallsflow.com/files/2026-11/13aad7ff96_tree-of-the-eternal-night-wallsflow-com.mp4"),
            asset("Dodge Challenger Hellcat", &[5],
                "https://play.wallsflow.com/files/2026-11/7b9eb51ba4_dodge-challenger-hellcat-wallsflow-com.mp4"),
            asset("Halo Warthog in the Snow", &[2, 5, 6, 15],
                "https://play.wallsflow.com/files/2026-11/fa4ada7397_halo-warthog-snowfall-wallsflow-com.mp4"),
            asset("Cosmic Drift", &[6, 10, 18],
                "https://play.wallsflow.com/files/2026-11/bfa55b87e3_cosmic-drift-wallsflow-com.mp4"),
        ])),
        Manual(URL_PROVIDER, "URL"),
    ]
};
