use super::catalogs::{asset, catalog};
use super::{
    ARCHIVE_SOURCE, NASA_EARTH_SOURCE, URL_PROVIDER, WIKIMEDIA_PROVIDER, WallpaperProviderChoice,
};

// Original images or published desktop sizes, with categories based on their content.
pub(super) const PROVIDERS: [WallpaperProviderChoice; 20] = {
    use WallpaperProviderChoice::{Automatic, Catalog, Manual};
    [
        Automatic(0),
        Automatic(1),
        Automatic(WIKIMEDIA_PROVIDER),
        Automatic(NASA_EARTH_SOURCE as u32),
        Automatic(ARCHIVE_SOURCE as u32),
        Catalog(&catalog(
            122,
            "Backiee",
            &[
                asset(
                    "Chureito Pagoda and Mount Fuji",
                    &[3, 9, 11],
                    "https://backiee.com/static/wallpapers/1000x563/189586.jpg",
                ),
                asset(
                    "Wet Road Between Tall Trees",
                    &[3, 7],
                    "https://backiee.com/static/wallpapers/1000x563/223754.jpg",
                ),
                asset(
                    "Moonlight over Tranquil Waters",
                    &[3, 8, 10],
                    "https://backiee.com/static/wallpapers/1000x563/148541.jpg",
                ),
                asset(
                    "Mountain Reflection in a Lake",
                    &[3, 11],
                    "https://backiee.com/static/wallpapers/1000x563/188303.jpg",
                ),
            ],
        )),
        Catalog(&catalog(
            109,
            "Basic Apple Guy",
            &[
                asset(
                    "Cider Gum",
                    &[7, 18],
                    "https://basicappleguy.com/s/CiderGum_Mac.png",
                ),
                asset(
                    "Silver Princess",
                    &[7, 18],
                    "https://basicappleguy.com/s/SilverPrincess_Mac.png",
                ),
                asset(
                    "Spotted Gum",
                    &[7, 18],
                    "https://basicappleguy.com/s/SpottedGum_Mac.png",
                ),
            ],
        )),
        Catalog(&catalog(
            118,
            "ESA Hubble",
            &[
                asset(
                    "Pillars of Creation",
                    &[6, 10],
                    "https://cdn.esahubble.org/archives/images/wallpaper5/heic1501a.jpg",
                ),
                asset(
                    "Westerlund 2",
                    &[6, 10],
                    "https://cdn.esahubble.org/archives/images/wallpaper5/heic1509a.jpg",
                ),
                asset(
                    "Bubble Nebula",
                    &[6, 10, 18],
                    "https://cdn.esahubble.org/archives/images/wallpaper5/heic1608a.jpg",
                ),
            ],
        )),
        Catalog(&catalog(
            117,
            "ESO",
            &[
                asset(
                    "Orion Nebula in Infrared",
                    &[6, 10],
                    "https://upload.wikimedia.org/wikipedia/commons/e/e0/ALMA_Reveals_Inner_Web_of_Stellar_Nursery_Orion_Nebula.jpg",
                ),
                asset(
                    "Carina Nebula from the VLT",
                    &[6, 10, 18],
                    "https://upload.wikimedia.org/wikipedia/commons/7/7a/Keyhole_in_the_Carina_Nebula_%28eso0905a_crop%29.jpg",
                ),
                asset(
                    "Supermassive Black Hole in M87",
                    &[6, 10, 18],
                    "https://upload.wikimedia.org/wikipedia/commons/c/cf/Black_hole_-_Messier_87.jpg",
                ),
            ],
        )),
        Catalog(&catalog(
            116,
            "Free Nature Stock",
            &[
                asset(
                    "Winter Mountain Landscape",
                    &[3, 11, 15],
                    "https://cdn.freenaturestock.com/photos/freenaturestock-2339.jpg",
                ),
                asset(
                    "Scenic Mountains at Sunset",
                    &[3, 11, 14],
                    "https://cdn.freenaturestock.com/photos/freenaturestock-2300.jpg",
                ),
                asset(
                    "Frosty Mountain Forest",
                    &[3, 7, 11, 15],
                    "https://cdn.freenaturestock.com/photos/freenaturestock-2096.jpg",
                ),
                asset(
                    "Snowy Mountain Valley",
                    &[3, 11, 15],
                    "https://cdn.freenaturestock.com/photos/freenaturestock-1955.jpg",
                ),
            ],
        )),
        Catalog(&catalog(
            113,
            "Kaboompics",
            &[
                asset(
                    "Botanical Leaf Silhouette",
                    &[7, 18],
                    "https://kaboompics.com/download/b6cb3328d09edc1bc53ed6b3862b4175/original",
                ),
                asset(
                    "Glass Office Buildings in Warsaw",
                    &[9],
                    "https://kaboompics.com/download/63bd2c08d2c9bf9328d2e0f23204de10/original",
                ),
                asset(
                    "Reflections in Modern Glass Architecture",
                    &[9, 18],
                    "https://kaboompics.com/download/8bc07274c194b05407542e062c827d45/original",
                ),
            ],
        )),
        Catalog(&catalog(
            123,
            "National Park Service",
            &[
                asset(
                    "Storm at Sunset over the Grand Canyon",
                    &[3, 14],
                    "https://www.nps.gov/common/uploads/structured_data/6C7F2214-CE4D-E366-A283BE0F4E65F83B.jpg",
                ),
                asset(
                    "Upper Yosemite Falls and Merced River",
                    &[3, 7, 13],
                    "https://www.nps.gov/common/uploads/structured_data/05383E91-AA28-2DDC-AB517507594F9FA6.jpg",
                ),
                asset(
                    "Mountain Reflection in Yellowstone",
                    &[3, 11, 14, 15],
                    "https://www.nps.gov/common/uploads/structured_data/2815637A-9869-FC9C-99461D0B36AA1922.jpg",
                ),
                asset(
                    "Bison in Yellowstone",
                    &[3, 12],
                    "https://www.nps.gov/common/uploads/structured_data/29EB105C-BCE3-4859-9B83F22E1091AA2F.jpg",
                ),
            ],
        )),
        Catalog(&catalog(
            121,
            "NOAA Ocean Exploration",
            &[
                asset(
                    "Jellyfish off Northern California",
                    &[8, 12],
                    "https://oceanexplorer.noaa.gov/wp-content/uploads/2024/07/ex2301-jellyfish-1920x1080-1.jpg",
                ),
                asset(
                    "Deep-Water Soft Coral",
                    &[8, 12],
                    "https://oceanexplorer.noaa.gov/wp-content/uploads/2024/12/ex1606-coral-1920x1080-1.jpg",
                ),
                asset(
                    "Corals and Sponges of Alaska",
                    &[8, 12],
                    "https://oceanexplorer.noaa.gov/wp-content/uploads/2024/02/ex2304-heartsponge-1920x1080-1.jpg",
                ),
            ],
        )),
        Catalog(&catalog(
            119,
            "NSF NOIRLab",
            &[
                asset(
                    "Galactic Dance",
                    &[6, 10],
                    "https://storage.noirlab.edu/media/archives/images/large/noirlab1912a.jpg",
                ),
                asset(
                    "Brown Dwarf Illustration",
                    &[6, 10, 18],
                    "https://storage.noirlab.edu/media/archives/images/large/noirlab2114a.jpg",
                ),
                asset(
                    "Quasars at Cosmic Noon",
                    &[6, 10],
                    "https://storage.noirlab.edu/media/archives/images/large/noirlab2309a.jpg",
                ),
            ],
        )),
        Catalog(&catalog(
            100,
            "Pexels",
            &[
                asset(
                    "Calm Mountain Lake",
                    &[3, 11],
                    "https://images.pexels.com/photos/346529/pexels-photo-346529.jpeg?auto=compress&cs=tinysrgb&w=2560",
                ),
                asset(
                    "Mountain Lake at Sunrise",
                    &[3, 11, 14],
                    "https://images.pexels.com/photos/5015141/pexels-photo-5015141.jpeg?auto=compress&cs=tinysrgb&w=2560",
                ),
                asset(
                    "Scenic Mountain Lake and Rocky Shoreline",
                    &[3, 11],
                    "https://images.pexels.com/photos/28638918/pexels-photo-28638918.jpeg?auto=compress&cs=tinysrgb&w=2560",
                ),
            ],
        )),
        Catalog(&catalog(
            107,
            "Simple Desktops",
            &[
                asset(
                    "Raspberry Pi",
                    &[18],
                    "https://static.simpledesktops.com/uploads/desktops/2023/02/23/Raspberry_Pi_Minimalist.png",
                ),
                asset(
                    "Saturn",
                    &[6, 10, 18],
                    "https://static.simpledesktops.com/uploads/desktops/2017/06/02/bg-wallpaper.png",
                ),
                asset(
                    "Triangle",
                    &[18],
                    "https://static.simpledesktops.com/uploads/desktops/2013/12/05/triangle.png",
                ),
                asset(
                    "Traffic",
                    &[5, 18],
                    "https://static.simpledesktops.com/uploads/desktops/2017/02/07/traffic.png",
                ),
            ],
        )),
        Catalog(&catalog(
            101,
            "Unsplash",
            &[
                asset(
                    "Mountains and a Lakeside Cabin",
                    &[3, 11],
                    "https://images.unsplash.com/photo-1470770841072-f978cf4d019e?auto=format&fit=max&w=2560&q=85",
                ),
                asset(
                    "Rocky Mountain Peaks",
                    &[3, 11],
                    "https://images.unsplash.com/photo-1464822759023-fed622ff2c3b?auto=format&fit=max&w=2560&q=85",
                ),
                asset(
                    "Desert Landscape",
                    &[3, 28],
                    "https://images.unsplash.com/photo-1500534314209-a25ddb2bd429?auto=format&fit=max&w=2560&q=85",
                ),
            ],
        )),
        Catalog(&catalog(
            110,
            "WallpaperHub",
            &[
                asset(
                    "Santa Justa, Spain",
                    &[3, 9],
                    "https://cdn.wallpaperhub.app/cloudcache/d/2/6/e/3/b/d26e3bc5ec50bc7ab37e501e47e08e6dd743fa4d.jpg",
                ),
                asset(
                    "Nice, France",
                    &[3, 8, 9],
                    "https://cdn.wallpaperhub.app/cloudcache/7/f/0/9/8/6/7f0986e67e766e6451f742a0efdf8e459be1208b.jpg",
                ),
                asset(
                    "Diving Humpback Whale",
                    &[8, 12],
                    "https://cdn.wallpaperhub.app/cloudcache/2/a/f/6/d/4/2af6d4fc57127bcef79aca03a9533e512ac865d4.jpg",
                ),
                asset(
                    "Trail of the Cedars",
                    &[3, 7],
                    "https://cdn.wallpaperhub.app/cloudcache/5/9/c/0/c/7/59c0c7b81cd67505e87a4c652eebec6300865ef1.jpg",
                ),
            ],
        )),
        Catalog(&catalog(
            104,
            "WallpapersWide",
            &[
                asset(
                    "Rainforest Waterfall",
                    &[3, 7, 13],
                    "https://wallpaperswide.com/download/rainforest_waterfall-wallpaper-3840x2160.jpg",
                ),
                asset(
                    "Sicao Green Tunnel",
                    &[3, 7],
                    "https://wallpaperswide.com/download/sicao_green_tunnel-wallpaper-3840x2160.jpg",
                ),
                asset(
                    "Inside Ocean Wave",
                    &[8],
                    "https://wallpaperswide.com/download/inside_ocean_wave-wallpaper-3840x2160.jpg",
                ),
                asset(
                    "Mountain Lakeside View",
                    &[3, 11],
                    "https://wallpaperswide.com/download/mountain_lakeside_view-wallpaper-3840x2160.jpg",
                ),
                asset(
                    "Ferrari SF90 Stradale",
                    &[5],
                    "https://wallpaperswide.com/download/ferrari_sf90_stradale_novitec-wallpaper-3840x2160.jpg",
                ),
            ],
        )),
        Manual(URL_PROVIDER, "URL"),
    ]
};
