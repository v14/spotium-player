-- Which screen the window shows. The app keeps where one has been
-- (`nav`), so that a page comes back as it was left.

local B = require("../bridge")

local M = {}

-- What the window shows: Home, Search, or the open page's uri. A page shows
-- from the moment the app has something of it.
M.current = ui.computed(function(): string
	local at, page = B.nav:get(), B.page:get()
	if at and (at.uri == B.HOME or at.uri == B.SEARCH) then
		return at.uri
	end
	local place = B.place:get()
	if place then
		return place.uri
	end
	return if page then page.uri else "nothing"
end)

function M.is_page(where: string): boolean
	return where ~= B.HOME and where ~= B.SEARCH and where ~= "nothing" and not M.is_place(where)
end

-- What is neither a page of songs nor Home nor the search: place.luau draws it.
function M.is_place(where: string): boolean
	local place = B.place:peek()
	return place ~= nil and place.uri == where
end

-- The lyrics lie over the page, and go when one goes somewhere else.
M.lyrics = ui.state("lyrics-open", false)
-- The library, grown over the page (panes.luau, sidebar.luau).
M.library = ui.state("library-wide", false)
-- The folders opened in it, one in the other.
M.folders = ui.state("library-folders", {} :: { string })

ui.effect(function()
	local _ = M.current:get()
	M.lyrics:set(false)
	M.library:set(false)
end)

ui.effect(function()
	if not M.library:get() then
		M.folders:set({})
	end
end)
-- The lyrics lie over the page, not over the library.
ui.effect(function()
	if M.lyrics:get() then
		M.library:set(false)
	end
end)

-- The full screen player lies over everything, and goes the same way.
M.full = ui.state("full-open", false)
ui.effect(function()
	if M.library:get() then
		M.full:set(false)
	end
end)
-- Settings lie over everything between the two bars, and go the same way
-- (settings/view.luau). Their field is the one to find things with.
M.settings = ui.state("settings-open", false)
M.find_setting = nil :: (() -> ())?

-- The library grows in what Settings cover.
ui.effect(function()
	if M.library:get() then
		M.settings:set(false)
	end
end)

-- A place one goes back or forward to comes as it was left, and one that is
-- opened starts at its top.
local returns = false

function M.returning(): boolean
	return returns
end

function M.open(uri: string)
	M.lyrics:set(false)
	M.library:set(false)
	M.full:set(false)
	M.settings:set(false)
	returns = false
	if uri ~= M.current:peek() then
		B.send("open", { uri = uri })
	end
end

function M.home()
	M.open(B.HOME)
end

function M.can_back(): boolean
	local at = B.nav:get()
	return M.settings:get() or M.library:get() or (at ~= nil and at.back)
end

function M.can_forward(): boolean
	local at = B.nav:get()
	return at ~= nil and at.forward
end

-- Out of the folder that is open in the wide library, or back to the page.
function M.library_back()
	local folders = M.folders:peek()
	if #folders > 0 then
		M.folders:set(table.move(folders, 1, #folders - 1, 1, {}))
	else
		M.library:set(false)
	end
end

function M.back()
	if M.settings:peek() then
		M.settings:set(false)
		return
	elseif M.library:peek() then
		M.library_back()
		return
	end
	local at = B.nav:peek()
	if at and at.back then
		returns = true
		B.send("go", { by = -1 })
	end
end

function M.forward()
	local at = B.nav:peek()
	M.settings:set(false)
	if at and at.forward then
		M.full:set(false)
		M.library:set(false)
		returns = true
		B.send("go", { by = 1 })
	end
end

-- The fields ----------------------------------------------------------------

-- The open page puts its filter's focus here, and the top bar the search's.
-- While one page gives way to the next both are there, so the one that
-- leaves takes back only its own.
local focus_filter: (() -> ())? = nil
local focus_search: (() -> ())? = nil

function M.on_find(f: () -> ()): () -> ()
	focus_filter = f
	return function()
		if focus_filter == f then
			focus_filter = nil
		end
	end
end

function M.on_search(f: () -> ()): () -> ()
	focus_search = f
	return function()
		if focus_search == f then
			focus_search = nil
		end
	end
end

function M.search()
	M.full:set(false)
	if focus_search then
		focus_search()
	end
end

function M.find()
	if M.settings:peek() and M.find_setting then
		M.find_setting()
	elseif M.is_page(M.current:peek()) and focus_filter then
		M.lyrics:set(false)
		M.library:set(false)
		M.full:set(false)
		focus_filter()
	else
		M.search()
	end
end

return M
