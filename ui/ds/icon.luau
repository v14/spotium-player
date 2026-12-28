-- The app's icons, drawn from their SVG source in the current text colour.
-- The outline ones come from Zeron's set (see licenses/Zeron-MIT.txt).

local function stroke(body: string, width: number?): string
	return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="{width or 1.75}" stroke-linecap="round" stroke-linejoin="round">{body}</svg>`
end

local function solid(body: string): string
	return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor">{body}</svg>`
end

local HEART =
	"M12 20.3c-.35 0-.7-.12-.97-.36C6.6 16.2 3.25 13.2 3.25 9.35 3.25 6.6 5.4 4.5 8.05 4.5c1.55 0 3.02.73 3.95 1.92.93-1.19 2.4-1.92 3.95-1.92 2.65 0 4.8 2.1 4.8 4.85 0 3.85-3.35 6.85-7.78 10.59-.27.24-.62.36-.97.36Z"

local SPEAKER = "M4.5 9.5h2.6L11 6.2c.5-.4 1.25-.05 1.25.6v10.4c0 .65-.75 1-1.25.6l-3.9-3.3H4.5a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1Z"

local ICONS = {
	home = stroke('<path d="M4 10.6 12 4l8 6.6V18a2 2 0 0 1-2 2h-3.2v-5.2H9.2V20H6a2 2 0 0 1-2-2Z"/>'),
	search = stroke('<circle cx="10.5" cy="10.5" r="6.5"/><path d="m15.5 15.5 4.5 4.5"/>'),
	heart = stroke(`<path d="{HEART}"/>`),
	["heart-solid"] = solid(`<path d="{HEART}"/>`),
	folder = stroke('<path d="M3 7a3 3 0 0 1 3-3h2.6a2 2 0 0 1 1.6.8L12 7h6a3 3 0 0 1 3 3v7a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3Z"/>'),
	chevron = stroke('<path d="M9.25 6.5 14.75 12l-5.5 5.5"/>'),
	caret = solid('<path d="M8.500 6.900v10.200c0 .85.95 1.350 1.650.85l6.700-5.100c.55-.4.55-1.250 0-1.700l-6.700-5.100c-.7-.5-1.650 0-1.650.85Z"/>'),
	["chevron-left"] = stroke('<path d="M14.75 6.5 9.25 12l5.5 5.5"/>'),
	["chevron-down"] = stroke('<path d="M17.5 9.25 12 14.75 6.5 9.25"/>'),
	check = stroke('<path d="m5.5 12.5 4.3 4.3 8.7-9.6"/>', 2),
	close = stroke('<path d="m7 7 10 10M17 7 7 17"/>'),
	copy = stroke('<rect x="8.5" y="8.5" width="11" height="11" rx="2.5"/><path d="M15.5 8.5V7A2.5 2.5 0 0 0 13 4.5H7A2.5 2.5 0 0 0 4.5 7v6A2.5 2.5 0 0 0 7 15.500h1.5"/>'),
	queue = stroke('<path d="M4 6.500h16M4 11.500h16M4 16.500h8M17.500 14.500v6M14.500 17.500h6"/>'),
	person = stroke('<circle cx="12" cy="8.2" r="3.7"/><path d="M4.800 19.800c.9-3.300 3.700-5 7.200-5s6.300 1.700 7.200 5"/>'),
	speaker = stroke('<rect x="6" y="3.500" width="12" height="17" rx="2.500"/><circle cx="12" cy="14" r="3"/><path d="M12 7.500v.1"/>'),
	library = stroke('<path d="M4.500 4.500v15M9.500 4.500v15M14.200 5.200l5.300 14"/>'),
	more = solid('<circle cx="5.500" cy="12" r="1.700"/><circle cx="12" cy="12" r="1.700"/><circle cx="18.500" cy="12" r="1.700"/>'),
	next_up = stroke('<path d="M4 12.500h16M4 16h16M4 19.500h16"/><rect x="4" y="4.500" width="16" height="4.500" rx="1.500"/>'),
	aside = stroke('<rect x="3.500" y="4.500" width="17" height="15" rx="3"/><path d="M14.500 4.500v15"/>'),
	["add-circle"] = stroke('<circle cx="12" cy="12" r="8.500"/><path d="M12 8.250v7.500M8.250 12h7.500"/>'),
	["check-circle"] = stroke('<circle cx="12" cy="12" r="8.500"/><path d="m8.250 12.300 2.500 2.500 5-5.400"/>'),
	sort = stroke('<path d="M20 7H4m11 5H4m5 5H4"/>'),
	arrow = stroke('<path d="M12 5.5v13m0 0 5-5m-5 5-5-5"/>'),
	["arrow-up"] = stroke('<path d="M12 18.5v-13m0 0 5 5m-5-5-5 5"/>'),
	warning = stroke('<path d="M10.3 4.6 3.4 16.9A2 2 0 0 0 5.1 20h13.8a2 2 0 0 0 1.7-3.1L13.7 4.6a2 2 0 0 0-3.4 0ZM12 9.5v4M12 16.6v.1"/>'),
	["no-network"] = stroke('<path d="M4.2 11.2A11 11 0 0 1 6.600 9.400M10.900 8.050A11 11 0 0 1 19.800 11.200M7.750 14.750A6 6 0 0 1 11.100 13.070M14.900 13.750A6 6 0 0 1 16.250 14.750M12 19v.1M4.750 4.750l14.500 14.500"/>'),
	["folder-note"] = solid('<path fill-rule="evenodd" d="M3 7a3 3 0 0 1 3-3h2.6a2 2 0 0 1 1.600.800L12 7h6a3 3 0 0 1 3 3v7a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3ZM14.800 9.700a.700.700 0 0 0-.850-.680l-3.400.750a.700.700 0 0 0-.550.680v3.500a1.800 1.800 0 1 0 1.400 1.750v-3.300l2-.450v1.500a1.800 1.800 0 1 0 1.400 1.750Z"/>'),
	note = stroke('<path d="M9 17.5V6.2l10-2v11.3"/><circle cx="6.5" cy="17.5" r="2.5"/><circle cx="16.5" cy="15.5" r="2.5"/>'),
	video = stroke('<rect x="3" y="6" width="12.5" height="12" rx="2.5"/><path d="m15.5 11 5-3v8l-5-3"/>'),
	shuffle = stroke('<path d="M3.5 7.5h2.6c1.5 0 2.9.75 3.7 2l2.8 5c.8 1.25 2.2 2 3.7 2h4M3.5 16.5h2.6c1.1 0 2.2-.4 3-1.15M12.9 9.1c.8-1 2-1.6 3.4-1.6h4M17.8 5l2.5 2.5L17.8 10M17.8 14l2.5 2.5-2.5 2.5"/>'),
	-- The arrows with a sparkle where the upper one begins.
	["smart-shuffle"] = stroke('<path d="M3.5 16.500h2.600c1.500 0 2.900-.750 3.700-2l2.800-5c.800-1.250 2.200-2 3.700-2h4M13.300 15.200c.800.850 1.900 1.300 3.100 1.300h3.900M17.800 5l2.500 2.500L17.800 10M17.800 14l2.500 2.500-2.500 2.500"/><path stroke="none" fill="currentColor" d="M6.200 2.200c.450 2.900 1.500 3.950 4.400 4.400-2.900.450-3.950 1.500-4.400 4.400-.450-2.900-1.500-3.950-4.400-4.400 2.900-.450 3.950-1.500 4.400-4.400Z"/>'),
	["repeat"] = stroke('<path d="M4 11.5V10a3.5 3.5 0 0 1 3.5-3.5H19M16.5 4 19 6.5 16.5 9M20 12.5V14a3.5 3.5 0 0 1-3.5 3.5H5M7.5 20 5 17.5 7.5 15"/>'),
	["repeat-one"] = stroke('<path d="M4 11.5V10a3.5 3.5 0 0 1 3.5-3.5H19M16.5 4 19 6.5 16.5 9M20 12.5V14a3.5 3.5 0 0 1-3.5 3.5H5M7.5 20 5 17.5 7.5 15M11.2 10.8l1.2-.8v4"/>'),
	play = solid('<path d="M7.5 5.2v13.6c0 .95 1.05 1.5 1.85 1l10.7-6.8c.75-.48.75-1.52 0-2L9.35 4.2c-.8-.5-1.85.05-1.85 1Z"/>'),
	pause = solid('<rect x="6" y="4.5" width="4.2" height="15" rx="1.4"/><rect x="13.8" y="4.5" width="4.2" height="15" rx="1.4"/>'),
	next = solid('<path d="M5 6.3v11.4c0 .9 1 1.45 1.75.95l8.5-5.7c.65-.45.65-1.45 0-1.9l-8.5-5.7C6 4.85 5 5.4 5 6.3Z"/><rect x="16.8" y="5" width="2.4" height="14" rx="1.2"/>'),
	previous = solid('<path d="M19 6.3v11.4c0 .9-1 1.45-1.75.95l-8.5-5.7c-.65-.45-.65-1.45 0-1.9l8.5-5.7c.75-.5 1.75.05 1.75.95Z"/><rect x="4.8" y="5" width="2.4" height="14" rx="1.2"/>'),
	volume = stroke(`<path d="{SPEAKER}"/><path d="M15.6 9.4a4 4 0 0 1 0 5.2M18 7a7.4 7.4 0 0 1 0 10"/>`),
	["volume-low"] = stroke(`<path d="{SPEAKER}"/><path d="M15.6 9.4a4 4 0 0 1 0 5.2"/>`),
	["volume-off"] = stroke(`<path d="{SPEAKER}"/><path d="m16 9.8 4.4 4.4M20.4 9.8 16 14.2"/>`),
	lyrics = stroke('<path d="M12.8 11.2 5.3 18.100a1.6 1.6 0 1 0 2.3 2.300l7.3-7.2"/><circle cx="15.5" cy="8.2" r="4.7"/>'),
	computer = stroke('<rect x="4.5" y="5" width="15" height="10.5" rx="2"/><path d="M2.75 19h18.5"/>'),
	phone = stroke('<rect x="7" y="3" width="10" height="18" rx="2.5"/><path d="M11 17.750h2"/>'),
	tv = stroke('<rect x="3" y="4.5" width="18" height="12.5" rx="2.5"/><path d="M8.5 20.500h7"/>'),
	cast = stroke('<path d="M4 8V7a2.5 2.5 0 0 1 2.5-2.500h11A2.5 2.5 0 0 1 20 7v9a2.5 2.5 0 0 1-2.5 2.500H14M4 19v.1M4 15.500a3.5 3.5 0 0 1 3.5 3.500M4 12a7 7 0 0 1 7 7"/>'),
	devices = stroke('<path d="M10 17.500H5.500A2.5 2.5 0 0 1 3 15V7a2.5 2.5 0 0 1 2.5-2.500h9M5.5 20.500H10"/><rect x="13.5" y="7.5" width="7.5" height="13" rx="2"/><circle cx="17.25" cy="16" r="1.5"/>'),
	friends = stroke('<circle cx="9" cy="8.7" r="3.2"/><path d="M2.9 19c.7-3 3.1-4.5 6.1-4.500s5.4 1.5 6.1 4.500M15.5 5.700a3.2 3.2 0 0 1 0 6M17.6 14.900c1.9.6 3.1 2 3.5 4.1"/>'),
	plus = stroke('<path d="M12 5.500v13M5.5 12h13"/>'),
	pencil = stroke('<path d="m5 19 .8-3.700L15.9 5.200a1.7 1.7 0 0 1 2.4 0l.5.500a1.7 1.7 0 0 1 0 2.400L8.7 18.200Z"/><path d="m14 7.1 2.9 2.9"/>'),
	trash = stroke('<path d="M4.5 6.750h15M9.5 6.500V5A1.5 1.5 0 0 1 11 3.500h2A1.5 1.5 0 0 1 14.5 5v1.500M6.5 7l.7 11.200a2 2 0 0 0 2 1.900h5.600a2 2 0 0 0 2-1.900L17.5 7M10.3 11v5M13.7 11v5"/>'),
	radio = stroke('<circle cx="12" cy="12" r="1.8"/><path d="M8.4 15.600a5.1 5.1 0 0 1 0-7.200M15.6 8.400a5.1 5.1 0 0 1 0 7.200M5.5 18.500a9.2 9.2 0 0 1 0-13M18.5 5.500a9.2 9.2 0 0 1 0 13"/>'),
	disc = stroke('<circle cx="12" cy="12" r="8.75"/><circle cx="12" cy="12" r="2.4"/>'),
	podcast = stroke('<rect x="9" y="3.5" width="6" height="10.5" rx="3"/><path d="M5.5 11.500a6.5 6.5 0 0 0 13 0M12 18v2.5"/>'),
	grid = stroke('<rect x="4.250" y="4.250" width="6.250" height="6.250" rx="1.600"/><rect x="13.500" y="4.250" width="6.250" height="6.250" rx="1.600"/><rect x="4.250" y="13.500" width="6.250" height="6.250" rx="1.600"/><rect x="13.500" y="13.500" width="6.250" height="6.250" rx="1.600"/>'),
	list = stroke('<path d="M10.500 7H20M10.500 17H20"/><rect x="4" y="4.750" width="4" height="4.500" rx="1.200"/><rect x="4" y="14.750" width="4" height="4.500" rx="1.200"/>'),
	lines = stroke('<path d="M4 6.500h16M4 12h16M4 17.500h16"/>'),
	expand = stroke('<path d="M13.500 5H19v5.500M19 5l-6 6M10.500 19H5v-5.500M5 19l6-6"/>'),
	keyboard = stroke('<rect x="3" y="6" width="18" height="12" rx="2.500"/><path d="M7 10v.1M10.350 10v.1M13.700 10v.1M17 10v.1M8 14h8"/>'),
	eye = stroke('<path d="M2.750 12S6 5.750 12 5.750 21.250 12 21.250 12 18 18.250 12 18.250 2.750 12 2.750 12Z"/><circle cx="12" cy="12" r="2.750"/>'),
	["eye-off"] = stroke('<path d="M9.800 6A9 9 0 0 1 12 5.750c6 0 9.250 6.250 9.250 6.250a16 16 0 0 1-2.600 3.300M6.400 7.500A15.500 15.500 0 0 0 2.750 12S6 18.250 12 18.250a9 9 0 0 0 4.600-1.250M10 10a2.750 2.750 0 0 0 3.900 3.900M4 4l16 16"/>'),
	minus = stroke('<path d="M5.5 12h13"/>'),
	-- The account's: pins, shared playlists, Jam, ratings and comments.
	pin = stroke('<path d="M9 4h6l-.7 6.2 3.2 3.3H6.500l3.200-3.300L9 4ZM12 13.500V20"/>'),
	["pin-solid"] = solid('<path d="M8.900 3.200h6.200c.55 0 .95.45.9 1l-.7 5.700 3 3.100c.55.6.15 1.500-.65 1.500H13v5a1 1 0 0 1-2 0v-5H6.350c-.8 0-1.200-.9-.65-1.500l3-3.100L8 4.200c-.05-.55.35-1 .9-1Z"/>'),
	sparkle = solid('<path d="M12 3.200c.35 0 .65.25.7.6.85 4.700 2.850 6.700 7.500 7.500.75.15.75 1.250 0 1.400-4.650.8-6.650 2.800-7.500 7.500-.1.75-1.300.75-1.400 0-.85-4.700-2.850-6.700-7.500-7.500-.75-.15-.75-1.250 0-1.400 4.650-.8 6.650-2.800 7.500-7.500.05-.35.35-.6.7-.6Z"/>'),
	star = stroke('<path d="m12 4.200 2.400 4.900 5.400.8-3.900 3.800.9 5.400-4.800-2.600-4.800 2.600.9-5.400-3.900-3.800 5.400-.8Z"/>'),
	["star-solid"] = solid('<path d="M11.100 3.700a1 1 0 0 1 1.800 0l2.200 4.500 4.900.7a1 1 0 0 1 .55 1.700L17 14.050l.85 4.900a1 1 0 0 1-1.450 1.050L12 17.700l-4.400 2.300a1 1 0 0 1-1.450-1.050l.85-4.900-3.550-3.450A1 1 0 0 1 4 8.900l4.900-.7Z"/>'),
	refresh = stroke('<path d="M19.500 12a7.500 7.500 0 1 1-2.300-5.400l2.300 2.200M19.500 4.300v4.500H15"/>'),
	link = stroke('<path d="M10 14a3.800 3.800 0 0 0 5.400 0l3-3A3.800 3.800 0 0 0 13 5.600l-1 1M14 10a3.800 3.800 0 0 0-5.400 0l-3 3a3.800 3.800 0 0 0 5.400 5.400l1-1"/>'),
	invite = stroke('<circle cx="10" cy="8.200" r="3.500"/><path d="M3.500 19.500c.8-3.200 3.300-4.800 6.500-4.800 1.300 0 2.500.25 3.500.8M18 14.500v6M15 17.500h6"/>'),
	chat = stroke('<path d="M7 4.500h10a3 3 0 0 1 3 3v6a3 3 0 0 1-3 3h-4.500L8 20v-3.500H7a3 3 0 0 1-3-3v-6a3 3 0 0 1 3-3Z"/>'),
	block = stroke('<circle cx="12" cy="12" r="8.500"/><path d="m6 6 12 12"/>'),
	["minus-circle"] = stroke('<circle cx="12" cy="12" r="8.500"/><path d="M8.250 12h7.500"/>'),
	leave = stroke('<path d="M13.500 4.500H7A2.500 2.500 0 0 0 4.500 7v10A2.500 2.500 0 0 0 7 19.500h6.500M10.500 12H20M16.500 8.500 20 12l-3.500 3.500"/>'),
	globe = stroke('<circle cx="12" cy="12" r="8.500"/><path d="M3.500 12h17M12 3.500c2.300 2.300 3.500 5.300 3.500 8.500s-1.200 6.200-3.500 8.500c-2.300-2.300-3.500-5.300-3.500-8.500s1.200-6.200 3.500-8.500Z"/>'),
	lock = stroke('<rect x="5.500" y="10.500" width="13" height="9.500" rx="2.500"/><path d="M8.500 10.500V8a3.500 3.500 0 0 1 7 0v2.500"/>'),
	jam = stroke('<circle cx="12" cy="9.300" r="2.600"/><path d="M7.300 18.500c.5-2.600 2.300-4 4.700-4s4.200 1.400 4.700 4M6 4.800a7.600 7.600 0 0 0 0 9M18 4.800a7.600 7.600 0 0 1 0 9"/>'),
	dj = stroke('<circle cx="12" cy="12" r="8.500"/><path d="M8.750 10.750v2.500M12 8.500v7M15.250 10.750v2.500"/>'),
	calendar = stroke('<rect x="4" y="5.500" width="16" height="14.500" rx="2.500"/><path d="M4 10h16M8.500 3.500v4M15.500 3.500v4"/>'),
	["map-pin"] = stroke('<path d="M12 20.500c3.700-3.700 6-6.900 6-10a6 6 0 0 0-12 0c0 3.100 2.300 6.300 6 10Z"/><circle cx="12" cy="10.500" r="2.200"/>'),
	out = stroke('<path d="M10 5.500H7A2.500 2.500 0 0 0 4.500 8v9A2.500 2.500 0 0 0 7 19.500h9a2.500 2.500 0 0 0 2.500-2.500v-3M14 4.500h5.500V10M19.200 4.800 11.500 12.500"/>'),
	clock = stroke('<circle cx="12" cy="12" r="8.500"/><path d="M12 7.250V12l3.200 2"/>'),
	bell = stroke('<path d="M6.500 16.500V11a5.500 5.500 0 0 1 11 0v5.500l1.500 1.500H5ZM10 20.250h4"/>'),
	compass = stroke('<circle cx="12" cy="12" r="8.500"/><path d="m15.200 8.800-1.800 4.600-4.600 1.800 1.800-4.600Z"/>'),
	chart = stroke('<path d="M5.500 19v-6.500M12 19V5M18.500 19v-9.500"/>'),
	-- The players.
	["full-screen"] = stroke('<path d="M14.5 4.5h5v5M19.250 4.750 14 10M9.5 19.500h-5v-5M4.750 19.250 10 14"/>'),
	["full-screen-exit"] = stroke('<path d="M19 10h-5V5M14.250 9.750 19.500 4.500M5 14h5v5M9.750 14.250 4.500 19.500"/>'),
	mini = stroke('<path d="M11 18.500H6A2.5 2.5 0 0 1 3.500 16V7.500A2.5 2.5 0 0 1 6 5h12a2.5 2.5 0 0 1 2.500 2.500V10"/><rect x="13.5" y="13" width="7.5" height="6" rx="1.700"/>'),
	moon = stroke('<path d="M19.600 14.400A8 8 0 0 1 9.600 4.400a8 8 0 1 0 10 10Z"/>'),
	["back-15"] = stroke('<path d="M4.500 12.500a7.500 7.500 0 1 0 2.600-5.700L4.500 9M4.500 5v4h4"/><path d="M9.300 11.200l1.100-.7v4.700M15.200 10.500h-2.300l-.2 2.100c1.500-.6 2.800.1 2.800 1.300 0 1.300-1.600 1.900-2.900 1.100" stroke-width="1.300"/>'),
	["forward-15"] = stroke('<path d="M19.500 12.500a7.500 7.500 0 1 1-2.600-5.700L19.500 9M19.500 5v4h-4"/><path d="M8.600 11.200l1.100-.7v4.700M14.500 10.500h-2.300l-.2 2.100c1.500-.6 2.800.1 2.800 1.300 0 1.300-1.600 1.900-2.900 1.100" stroke-width="1.300"/>'),
	chapters = stroke('<path d="M9.500 6.500H20M9.500 12H20M9.500 17.500H20M4.500 6.500h.1M4.500 12h.1M4.500 17.500h.1"/>'),
	transcript = stroke('<path d="M6.500 4.500h11A2.5 2.5 0 0 1 20 7v7a2.5 2.5 0 0 1-2.500 2.500H12l-4 3.500v-3.500H6.500A2.5 2.500 0 0 1 4 14V7a2.500 2.500 0 0 1 2.500-2.500ZM8 9h8M8 12.500h5"/>'),
	spectrum = stroke('<path d="M4.500 10.500v3M8.250 7v10M12 4.500v15M15.750 8.500v7M19.500 10.500v3"/>'),
	translate = stroke('<path d="M4 6.500h9M8.500 4.500v2M11 6.500c-.7 3.500-3 6-6.500 7.500M6.200 9.500c1 2 2.800 3.500 5 4.300M12 19.500l4-9.500 4 9.500M13.300 16.500h5.400"/>'),
	info = stroke('<circle cx="12" cy="12" r="8.500"/><path d="M12 11.500v4.500M12 8v.1"/>'),
	-- Settings.
	gear = stroke('<circle cx="12" cy="12" r="3"/><path d="M12 3.500v2.700M12 17.800v2.700M3.500 12h2.700M17.800 12h2.700M6 6l1.900 1.900M16.100 16.100 18 18M18 6l-1.900 1.900M7.900 16.100 6 18"/>'),
	palette = stroke('<path d="M12 3.500a8.500 8.500 0 1 0 0 17c1.300 0 1.900-.8 1.900-1.700 0-1.300-1-1.600-1-2.700 0-.9.7-1.500 1.700-1.500h1.900a4 4 0 0 0 4-4c0-4-3.800-7.100-8.500-7.100Z"/><path d="M7.700 12.200v.1M9.500 8.200v.1M14 7.500v.1"/>'),
	swatch = stroke('<rect x="4" y="4.500" width="16" height="15" rx="3"/><path d="M12 4.500v15M4 12h8"/>'),
	sliders = stroke('<path d="M6.500 4.500v7M6.500 15.500v4M12 4.500v2M12 10.500v9M17.500 4.500v9M17.500 17.500v2"/><circle cx="6.500" cy="13.500" r="2"/><circle cx="12" cy="8.500" r="2"/><circle cx="17.500" cy="15.500" r="2"/>'),
	["play-circle"] = stroke('<circle cx="12" cy="12" r="8.500"/><path d="M10.200 8.900v6.200l5-3.100Z"/>'),
	storage = stroke('<path d="M4.500 7c0-1.700 3.400-3 7.500-3s7.500 1.300 7.500 3-3.400 3-7.500 3-7.500-1.300-7.500-3ZM4.500 7v10c0 1.700 3.400 3 7.500 3s7.500-1.300 7.500-3V7M4.500 12c0 1.700 3.400 3 7.500 3s7.500-1.300 7.500-3"/>'),
	network = stroke('<circle cx="12" cy="5.700" r="2.200"/><circle cx="5.700" cy="17.500" r="2.200"/><circle cx="18.300" cy="17.500" r="2.200"/><path d="M12 8v4.500M12 12.500l-4.700 3.300M12 12.500l4.700 3.300"/>'),
	-- Your own files going to your account: `import` with its arrow up, as it
	-- would else look like a download beside a play button.
	upload = stroke('<path d="M12 14.500V4M12 4l-4 4M12 4l4 4M4.500 16v1.500a2.500 2.500 0 0 0 2.500 2.500h10a2.500 2.500 0 0 0 2.500-2.500V16"/>'),
	import = stroke('<path d="M12 4v10.500M12 14.500l-4-4M12 14.500l4-4M4.500 16v1.500a2.500 2.500 0 0 0 2.500 2.500h10a2.500 2.500 0 0 0 2.500-2.500V16"/>'),
	-- The app's own mark: a record in two halves, slid apart.
	mark = solid('<path d="M11.653 2.665A0.636 0.636 0 0 0 10.959 2.032A7.572 7.572 0 0 0 10.959 17.113A0.636 0.636 0 0 0 11.653 16.479ZM12.347 7.521A0.636 0.636 0 0 1 13.041 6.887A7.572 7.572 0 0 1 13.041 21.968A0.636 0.636 0 0 1 12.347 21.335Z"/>'),
}

export type Props = {
	[number]: string | () -> string,
	size: number?,
	color: any?,
	opacity: any?,
	ref: any?,
}

return function(props: Props): Node
	local name = props[1]
	local size = props.size or 16
	return ui.svg {
		src = if type(name) == "function"
			then function()
				return `code:{(ICONS :: any)[name()]}`
			end
			else `code:{(ICONS :: any)[name]}`,
		w = size,
		h = size,
		shrink = 0,
		tint = props.color or "currentColor",
		opacity = props.opacity,
		ref = props.ref,
		-- What it stands in says its name.
		aria_hidden = true,
	}
end
