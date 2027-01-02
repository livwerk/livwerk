type AirSun = Words & { power?: number; tint?: Hex };
interface AirClouds { cover?: number; base?: number; height?: number; size?: number; density?: number; fray?: number; veil?: number; seed?: number }
interface AirFog { density?: number; base?: number; height?: number; patch?: number }
interface AirSea { level?: number; height?: number; length?: number; chop?: number; foam?: number; tint?: Hex; clarity?: number; seed?: number; fish?: number; mantas?: number }
interface AirOptions { sun?: AirSun; haze?: number; ozone?: number; ground?: number; stars?: number; night?: boolean; hour?: number; day?: number; rain?: number; thunder?: boolean; clouds?: number | AirClouds; fog?: number | AirFog; wind?: Words; sea?: boolean | number | AirSea; inside?: { at: V3; size: V3 } }
interface AirSky { (show?: boolean): void; readonly settings: object }
declare function air(options?: AirOptions): AirSky;
