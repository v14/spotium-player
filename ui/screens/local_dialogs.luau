-- What Local Files asks and shows over the window: the files about to be
-- imported, whether to remove some, and who may play one.

local B = require("../bridge")
local Button = require("../ds/button")
local Cover = require("../ds/cover")
local Field = require("../ds/field")
local Icon = require("../ds/icon")
local IconButton = require("../ds/icon_button")
local Option = require("./option")
local Spinner = require("../ds/spinner")
local format = require("../format")
local local_files = require("./local_files")
local scrollbar = require("../ds/scrollbar")
local sheet = require("./sheet")

local M = {}

-- What Spotify takes.
local TITLE, WORDS = 200, 4000

local function cut(text: string, most: number): string
	text = sheet.trim(text)
	local after = utf8.offset(text, most + 1)
	return if after then text:sub(1, after - 1) else text
end

-- Importing ----------------------------------------------------------------

type Draft = { title: State<string>, words: State<string>, explicit: State<boolean>, kept: State<boolean> }
type Drafts = { [string]: Draft }

local One = ui.component(function(props: { file: B.Picked, drafts: Drafts, alone: boolean, touched: State<number> }): Node
	local file = props.file
	local draft: Draft = {
		title = ui.use_state(file.title),
		words = ui.use_state(""),
		explicit = ui.use_state(false),
		kept = ui.use_state(true),
	}
	local more = ui.use_state(props.alone)
	props.drafts[file.id] = draft
	ui.on_cleanup(function()
		props.drafts[file.id] = nil
	end)
	return ui.show(draft.kept, function()
		return ui.column {
			id = `import-{file.id}`,
			role = "group",
			label = file.title,
			w_full = true,
			p = 12,
			gap = 12,
			rounded = 12,
			bg = "$app.quiet",
			ui.row {
				w_full = true,
				gap = 12,
				items = "end",
				Cover {
					src = function()
						return file.image
					end,
					size = 56,
					rounded = 6,
				},
				ui.div {
					grow = 1,
					basis = 0,
					min_w = 0,
					Field { id = `import-title-{file.id}`, label = "Title", value = draft.title, autofocus = props.alone },
				},
				if props.alone
					then nil
					else ui.div {
						h = 38,
						shrink = 0,
						justify = "center",
						IconButton {
							id = `import-leave-{file.id}`,
							icon = "close",
							label = function()
								return `Leave out {draft.title:get()}`
							end,
							size = 30,
							glyph = 14,
							on_click = function()
								draft.kept:set(false)
								props.touched:set(props.touched:peek() + 1)
							end,
						},
					},
			},
			ui.row {
				w_full = true,
				gap = 10,
				items = "center",
				ui.text {
					if file.artists and file.artists ~= ""
						then `{file.artists} • {format.clock(file.duration_ms)}`
						else format.clock(file.duration_ms),
					literal = true,
					grow = 1,
					basis = 0,
					min_w = 0,
					truncate = true,
					align = "left",
					text_size = "$type.12.5",
					color = "$text.secondary",
				},
				ui.show(function()
					return not more:get()
				end, function()
					return Button {
						id = `import-more-{file.id}`,
						label = "Details",
						on_click = function()
							more:set(true)
						end,
					}
				end),
			},
			ui.show(more, function()
				return ui.column {
					w_full = true,
					gap = 10,
					Field { id = `import-words-{file.id}`, label = "Description", placeholder = "Say what it is, if you like", value = draft.words, lines = 2 },
					Option {
						id = `import-explicit-{file.id}`,
						label = "Explicit",
						text = "It has strong language or content for adults.",
						on = function()
							return draft.explicit:get()
						end,
						act = function(on)
							draft.explicit:set(on)
						end,
					},
				}
			end),
		}
	end)
end)

local function no_pick()
	B.send("local_pick_close")
end

local Import = ui.component(function(): Node
	-- Closing, it keeps what it showed.
	local last: B.Picking = { reading = true, files = {}, left_ms = 0 }
	local picked = ui.computed(function(): B.Picking
		local files = B.local_files:get()
		last = if files and files.picked then files.picked else last
		return last
	end)
	local files = ui.computed(function(): { B.Picked }
		return picked:get().files
	end)
	local drafts: Drafts = {}
	-- Goes up as a file is left out.
	local touched = ui.use_state(0)
	local function kept(): { B.Picked }
		touched:get()
		local out = {}
		for _, file in picked:get().files do
			local draft = drafts[file.id]
			if draft == nil or draft.kept:peek() then
				table.insert(out, file)
			end
		end
		return out
	end
	local length = ui.computed(function(): number
		local sum = 0
		for _, file in kept() do
			sum += file.duration_ms
		end
		return sum
	end)
	local function too_long(): boolean
		return length:get() > picked:get().left_ms
	end
	local function ready(): boolean
		if picked:get().reading or #kept() == 0 or too_long() then
			return false
		end
		for _, file in kept() do
			local draft = drafts[file.id]
			if draft and sheet.trim(draft.title:get()) == "" then
				return false
			end
		end
		return true
	end
	local function import()
		if not ready() then
			return
		end
		local out = {}
		for i, file in kept() do
			local draft = drafts[file.id]
			out[i] = {
				id = file.id,
				title = cut(if draft then draft.title:peek() else file.title, TITLE),
				description = if draft then cut(draft.words:peek(), WORDS) else "",
				explicit = draft ~= nil and draft.explicit:peek(),
			}
		end
		B.send("local_import", { files = out })
	end
	return ui.column {
		w_full = true,
		gap = 14,
		sheet.title("Import to your library"),
		sheet.words("The files are sent to your Spotify account and play on all your devices. Import only what you have the right to use."),
		ui.show(function()
			return picked:get().reading
		end, function()
			return ui.row {
				w_full = true,
				h = 90,
				gap = 10,
				items = "center",
				justify = "center",
				role = "status",
				color = "$text.secondary",
				Spinner { size = 16 },
				ui.text { "Reading the files…", text_size = "$type.13" },
			}
		end, function()
			return ui.scroll {
				id = "import-files",
				w_full = true,
				max_h = 380,
				scrollbar = scrollbar(6),
				ui.each(files, function(file: B.Picked)
					return One { file = file, drafts = drafts, alone = #picked:peek().files == 1, touched = touched }
				end, {
					w_full = true,
					gap = 8,
					key = function(file: B.Picked)
						return file.id
					end,
				}),
			}
		end),
		ui.show(function()
			return (picked:get().left_out or "") ~= ""
		end, function()
			return sheet.words(function()
				return `{picked:get().left_out or ""}.`
			end)
		end),
		sheet.problem(function()
			if picked:get().reading or not too_long() then
				return nil
			end
			local left = picked:get().left_ms
			if left < 60000 then
				return "Your hours for importing are used up."
			end
			return `That is {format.length(length:get())}. You have {format.length(left)} left.`
		end),
		sheet.buttons(no_pick, Button {
			id = "dialog-import",
			label = "Import",
			tone = "primary",
			disabled = function()
				return not ready()
			end,
			on_click = import,
		}),
	}
end)

-- Removing -----------------------------------------------------------------

local function keep()
	local_files.removing:set(nil)
end

local function Remove(): Node
	local asked = local_files.removing:peek() :: local_files.Asked
	local many = #asked.uris > 1
	return ui.column {
		w_full = true,
		gap = 12,
		sheet.title(if many then `Remove {#asked.uris} files from your account?` else "Remove this file from your account?"),
		sheet.words(
			(if many then "They are" else `“{asked.name or "It"}” is`)
				.. " deleted from Spotify. Your other devices and the people you shared with can't play "
				.. (if many then "them" else "it")
				.. " any more."
				.. (if not asked.mac then "" elseif many then " The files on this Mac stay." else " The file on this Mac stays.")
		),
		sheet.buttons(keep, Button {
			id = "dialog-remove",
			label = "Remove",
			tone = "danger",
			on_click = function()
				for _, uri in asked.uris do
					B.send("local_remove", { uri = uri })
				end
				keep()
			end,
		}),
	}
end

-- People -------------------------------------------------------------------

local function no_people()
	B.send("local_people")
end

local function person(uri: string, who: B.LocalPerson, live: State<any>): Node
	return ui.row {
		id = `local-person-{who.id}`,
		role = "group",
		label = who.name,
		w_full = true,
		h = 48,
		gap = 12,
		items = "center",
		Cover {
			src = function()
				return live:get().image
			end,
			size = 34,
			rounded = 17,
			icon = "person",
		},
		ui.text {
			function()
				return live:get().name
			end,
			literal = true,
			grow = 1,
			basis = 0,
			min_w = 0,
			truncate = true,
			align = "left",
			text_size = "$type.13.5",
			weight = 500,
		},
		Button {
			id = `local-take-back-{who.id}`,
			label = "Take back",
			disabled = function()
				return live:get().pending
			end,
			on_click = function()
				B.send("local_take_back", { uri = uri, id = who.id })
			end,
		},
	}
end

local People = ui.component(function(): Node
	local last = (B.local_files:peek() :: any).people :: B.LocalPeople
	local people = ui.computed(function(): B.LocalPeople
		local files = B.local_files:get()
		last = if files and files.people then files.people else last
		return last
	end)
	local uri = last.uri
	local items = ui.computed(function(): { B.LocalPerson }
		return people:get().items
	end)
	return ui.column {
		w_full = true,
		gap = 14,
		sheet.title("People and access"),
		sheet.words(function()
			local now = people:get()
			local most = if now.most then `Up to {now.most} people` else "People"
			return `{most} with a link can play “{now.name}”.`
		end),
		ui.switch(function()
			local now = people:get()
			return if now.loading then "loading" elseif now.error then "error" elseif #now.items == 0 then "none" else "people"
		end, {
			loading = function()
				return ui.row { w_full = true, h = 70, items = "center", justify = "center", role = "status", label = "Loading", Spinner { size = 18 } }
			end,
			error = function()
				return sheet.problem(function()
					return people:get().error
				end)
			end,
			none = function()
				return ui.row {
					w_full = true,
					h = 56,
					gap = 10,
					items = "center",
					color = "$text.secondary",
					Icon { "friends", size = 18 },
					ui.text { "Nobody else can play it yet.", text_size = "$type.13" },
				}
			end,
			people = function()
				return ui.scroll {
					role = "list",
					label = "People with access",
					w_full = true,
					max_h = 320,
					scrollbar = scrollbar(6),
					ui.each(items, function(who: B.LocalPerson, _index: any, live: State<any>)
						return person(uri, who, live)
					end, {
						w_full = true,
						key = function(who: B.LocalPerson)
							return who.id
						end,
					}),
				}
			end,
		}),
		sheet.buttons(no_people, Button {
			id = "local-link",
			label = "Copy link",
			tone = "primary",
			on_click = function()
				B.send("local_share", { uri = uri })
			end,
		}, "Close"),
	}
end)

function M.view(): Node
	return ui.div {
		absolute = true,
		w = 0,
		h = 0,
		sheet.view {
			open = function()
				local files = B.local_files:get()
				return files ~= nil and files.picked ~= nil
			end,
			on_close = no_pick,
			label = "Import to your library",
			w = 480,
			build = function()
				return Import {}
			end,
		},
		sheet.view {
			open = function()
				return local_files.removing:get() ~= nil
			end,
			on_close = keep,
			label = "Remove from your account?",
			build = Remove,
		},
		sheet.view {
			open = function()
				local files = B.local_files:get()
				return files ~= nil and files.people ~= nil
			end,
			on_close = no_people,
			label = "People and access",
			w = 440,
			build = function()
				return People {}
			end,
		},
	}
end

return M
