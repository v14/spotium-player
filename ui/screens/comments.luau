-- What people say about an episode, and the listener's own words. Nothing is
-- sent or deleted before it was asked once more.

local B = require("../bridge")
local Button = require("../ds/button")
local Cover = require("../ds/cover")
local Icon = require("../ds/icon")
local IconButton = require("../ds/icon_button")
local Note = require("../ds/note")
local Skeleton = require("../ds/skeleton")
local Spinner = require("../ds/spinner")
local format = require("../format")
local scrollbar = require("../ds/scrollbar")
local sheet = require("./sheet")

local M = {}

local MOST = 500
local RULES = "https://www.spotify.com/safetyandprivacy/platform-rules"

type About = { uri: string, name: string }
local about = ui.state("comments-about", nil :: About?)
-- Spotify's rules are shown before the listener's first comment, once.
local knows = ui.persist("comment-rules", false)

function M.can(uri: string): boolean
	return B.account:peek() ~= nil and uri:find("^spotify:episode:") ~= nil
end

function M.open(uri: string, name: string)
	about:set { uri = uri, name = name }
	B.send("comments_shown", { uri = uri })
end

local function close()
	if about:peek() then
		about:set(nil)
		B.send("comments_shown")
	end
end

local function read(): B.Comments?
	local all: B.Comments?, now = B.comments:get(), about:get()
	return if all and now and all.uri == now.uri then all else nil
end

local function ago(ms: number): string
	local minutes = math.max(0, os.time() - ms // 1000) // 60
	if minutes < 1 then
		return "Just now"
	elseif minutes < 60 then
		return `{minutes} min ago`
	elseif minutes < 60 * 24 then
		return `{minutes // 60} hr ago`
	elseif minutes < 60 * 24 * 365 then
		local days = minutes // (60 * 24)
		return if days == 1 then "Yesterday" else `{days} days ago`
	end
	local years = minutes // (60 * 24 * 365)
	return if years == 1 then "1 year ago" else `{years} years ago`
end

-- Words that are pressed, under a comment.
local function act(words: string, name: string, press: () -> (), id: string?): Node
	return ui.row {
		id = id,
		role = "button",
		label = name,
		focusable = true,
		focus_on_press = false,
		h = 24,
		px = 8,
		items = "center",
		rounded = 6,
		color = "$text.secondary",
		hover = { bg = "$hover", color = "$text.primary" },
		on_click = press,
		on_key = function(e)
			if e.key == "Enter" or e.key == " " then
				press()
				return true
			end
			return nil
		end,
		ui.text { words, text_size = "$type.12", weight = 600 },
	}
end

type Reply = State<{ id: string, name: string }?>

local function one(item: B.Comment, live: State<any>, reply: Reply, answer: boolean): Node
	local id = item.id
	local shown = ui.use_state(not item.sensitive)
	local deleting = ui.use_state(false)
	local reading = ui.use_state(false)
	local function now(): B.Comment
		return live:get()
	end
	-- The answers came, or none will.
	ui.effect(function()
		if now().answers then
			reading:set(false)
		end
	end)
	local size = if answer then 24 else 32
	return ui.row {
		role = "listitem",
		label = `{item.name}: {if item.sensitive then "a sensitive comment" else item.text}`,
		w_full = true,
		gap = 11,
		py = if answer then 7 else 11,
		items = "start",
		opacity = function()
			return if now().pending then 0.6 else 1
		end,
		Cover {
			src = function()
				return now().image
			end,
			size = size,
			rounded = size / 2,
			icon = "person",
		},
		ui.column {
			grow = 1,
			basis = 0,
			min_w = 0,
			gap = 3,
			ui.row {
				w_full = true,
				h = 18,
				gap = 7,
				items = "center",
				ui.text { item.name, literal = true, shrink = 1, min_w = 0, truncate = true, align = "left", text_size = "$type.12.5", weight = 650 },
				if item.at then ui.text { ago(item.at), shrink = 0, text_size = "$type.12", color = "$text.secondary" } else nil,
				ui.show(function()
					return now().pinned
				end, function()
					return ui.row {
						shrink = 0,
						gap = 4,
						items = "center",
						color = "$text.secondary",
						Icon { "pin-solid", size = 11 },
						ui.text { "Pinned", text_size = "$type.12" },
					}
				end),
			},
			ui.show(shown, function()
				return ui.text {
					function()
						return now().text
					end,
					literal = true,
					w_full = true,
					wrap = true,
					align = "left",
					selectable = true,
					text_size = "$type.13.5",
					line_height = "$line.19",
				}
			end, function()
				return ui.row {
					w_full = true,
					gap = 6,
					items = "center",
					ui.text { "This comment may be sensitive.", min_w = 0, truncate = true, text_size = "$type.13", color = "$text.secondary" },
					act("Show", "Show the sensitive comment", function()
						shown:set(true)
					end),
				}
			end),
			ui.show(function()
				return now().waiting
			end, function()
				return ui.text {
					"Only you see it until the podcast accepts it.",
					w_full = true,
					wrap = true,
					text_size = "$type.12",
					color = "$text.secondary",
				}
			end),
			ui.show(deleting, function()
				return ui.row {
					w_full = true,
					gap = 8,
					pt = 4,
					items = "center",
					wrap = true,
					ui.text { "Delete this comment?", text_size = "$type.12.5", weight = 600 },
					act("Delete", "Delete the comment", function()
						deleting:set(false)
						B.send("comment_delete", { id = id })
					end, "comment-delete-yes"),
					act("Keep", "Keep the comment", function()
						deleting:set(false)
					end),
				}
			end, function()
				return ui.row {
					w_full = true,
					ml = -8,
					gap = 2,
					items = "center",
					ui.show(function()
						return now().likes > 0
					end, function()
						return ui.row {
							role = "img",
							label = `{format.count(now().likes)} likes`,
							h = 24,
							px = 8,
							gap = 5,
							items = "center",
							color = "$text.secondary",
							Icon { "heart", size = 13 },
							ui.text {
								function()
									return format.count(now().likes)
								end,
								text_size = "$type.12",
							},
						}
					end),
					if answer
						then nil
						else ui.show(function()
							local all = read()
							return all ~= nil and all.can_reply and not now().pending
						end, function()
							return act("Reply", `Reply to {item.name}`, function()
								reply:set { id = id, name = item.name }
							end, `reply-{id}`)
						end),
					if answer
						then nil
						else ui.show(function()
							return (now().replies or 0) > 0 and now().answers == nil and not reading:get()
						end, function()
							local count = now().replies or 0
							local words = if count == 1 then "1 reply" else `{format.count(count)} replies`
							return act(words, `Show {words}`, function()
								reading:set(true)
								B.send("comment_replies", { id = id })
								-- Ask again, if none came.
								ui.after(12000, function()
									reading:set(false)
								end)
							end, `replies-{id}`)
						end),
					ui.show(reading, function()
						return ui.div { px = 8, Spinner { size = 13, color = "$text.secondary", label = "Loading replies" } }
					end),
					ui.show(function()
						return now().mine and not now().pending
					end, function()
						return act("Delete", "Delete your comment", function()
							deleting:set(true)
						end, `delete-{id}`)
					end),
				}
			end),
			if answer
				then nil
				else ui.each(ui.computed(function(): { B.Comment }
					return now().answers or {}
				end), function(below: B.Comment, _index: any, row: State<any>)
					return one(below, row, reply, true)
				end, { w_full = true, key = function(below: B.Comment)
					return below.id
				end }),
		},
	}
end

local function bones(): Node
	local out: any = { w_full = true, px = 20, label = "Loading", role = "status", opacity = Skeleton.breath() }
	for i = 1, 5 do
		out[i] = ui.row {
			w_full = true,
			py = 11,
			gap = 11,
			Skeleton.bar { w = 32, h = 32, rounded = 16 },
			ui.column { gap = 8, pt = 3, Skeleton.bar { w = 120, h = 9 }, Skeleton.bar { w = 340 - i * 30, h = 10 } },
		}
	end
	return ui.column(out)
end

-- The field, and what is asked before its words go out.
local Write = ui.component(function(props: { reply: Reply }): Node
	local text = ui.use_state("")
	local asking = ui.use_state(false)
	local reply = props.reply
	local field: any = ui.ref()
	local function count(): number
		local words = sheet.trim(text:get())
		return utf8.len(words) or #words
	end
	local function good(): boolean
		local all = read()
		return count() > 0 and count() <= MOST and all ~= nil and not all.sending
	end
	-- The words stay in the field until they are among the comments.
	local sent: string? = nil
	ui.effect(function()
		local all = read()
		if not all or all.sending or not sent then
			return
		end
		local function holds(list: { B.Comment }): boolean
			for _, item in list do
				if (item.mine and item.text == sent) or (item.answers and holds(item.answers)) then
					return true
				end
			end
			return false
		end
		if holds(all.items) then
			sent = nil
			text:set("")
			reply:set(nil)
		end
	end)
	ui.effect(function()
		local input = field:get()
		if reply:get() and input then
			input:focus()
		end
	end)
	local function ask()
		if good() then
			asking:set(true)
		end
	end
	local function post()
		asking:set(false)
		knows:set(true)
		local words, to = sheet.trim(text:peek()), reply:peek()
		sent = words
		B.send("comment_add", { text = words, to = if to then to.id else nil })
	end
	return ui.column {
		relative = true,
		w_full = true,
		shrink = 0,
		px = 20,
		pt = 12,
		pb = 18,
		gap = 10,
		ui.div { absolute = true, top = 0, left = 0, right = 0, h = 1, bg = "$border" },
		ui.show(asking, function()
			return ui.column {
				w_full = true,
				gap = 8,
				ui.text {
					function()
						return if reply:get() then "Post this reply?" else "Post this comment?"
					end,
					heading = 3,
					text_size = "$type.14.5",
					weight = 650,
				},
				ui.scroll {
					w_full = true,
					max_h = 76,
					scrollbar = scrollbar(6),
					overscroll = "contain",
					ui.text {
						function()
							return text:get()
						end,
						literal = true,
						w_full = true,
						wrap = true,
						align = "left",
						text_size = "$type.13",
						line_height = "$line.19",
					},
				},
				if knows:peek()
					then sheet.words("Everybody can read it, with your name and picture.")
					else ui.rich {
						"Everybody can read it, with your name and picture. Be kind and stay on topic: ",
						ui.span { "Spotify’s community rules", href = RULES, color = "$accent" },
						" hold here.",
						id = "comment-rules",
						w_full = true,
						wrap = true,
						text_size = "$type.13.5",
						line_height = "$line.20",
						color = "$text.secondary",
					},
				sheet.buttons(function()
					asking:set(false)
				end, Button { id = "comment-post", label = "Post", tone = "primary", on_click = post }, "Back"),
			}
		end, function()
			return ui.column {
				w_full = true,
				gap = 8,
				ui.show(function()
					return reply:get() ~= nil
				end, function()
					local to = reply:peek() :: any
					return ui.row {
						w_full = true,
						h = 22,
						gap = 6,
						items = "center",
						ui.text { `Replying to {to.name}`, literal = true, shrink = 1, min_w = 0, truncate = true, text_size = "$type.12", weight = 600, color = "$text.secondary" },
						IconButton { icon = "close", label = "Don't reply", size = 22, glyph = 12, on_click = function()
							reply:set(nil)
						end },
					}
				end),
				ui.row {
					w_full = true,
					gap = 10,
					items = "end",
					ui.textarea {
						id = "comment-text",
						ref = field,
						label = "Your comment",
						placeholder = "Say something about this episode",
						value = text,
						grow = 1,
						basis = 0,
						min_w = 0,
						h = 58,
						px = 12,
						py = 9,
						rounded = 9,
						bg = "$app.field",
						border = 1,
						border_color = "$border",
						text_size = "$type.13.5",
						line_height = "$line.19",
					},
					ui.show(function()
						local all = read()
						return all ~= nil and all.sending
					end, function()
						return sheet.busy("Posting")
					end, function()
						return Button { id = "comment-send", label = "Post", tone = "primary", disabled = function()
							return not good()
						end, on_click = ask }
					end),
				},
				ui.show(function()
					return count() > MOST - 100
				end, function()
					return ui.text {
						function()
							return `{count()} of {MOST}`
						end,
						id = "comment-count",
						tabular = true,
						text_size = "$type.12",
						color = function()
							return if count() > MOST then "$app.danger" else "$text.secondary"
						end,
					}
				end),
			}
		end),
	}
end)

local Sheet = ui.component(function(props: { name: string }): Node
	local reply = ui.use_state(nil :: { id: string, name: string }?)
	-- An answer that never came is said, not waited for.
	local late = ui.use_state(false)
	ui.after(12000, function()
		late:set(true)
	end)
	local items = ui.computed(function(): { B.Comment }
		local all = read()
		return if all then all.items else {}
	end)
	return ui.column {
		id = "comments",
		w_full = true,
		h_full = true,
		ui.row {
			w_full = true,
			shrink = 0,
			pl = 20,
			pr = 12,
			pt = 14,
			pb = 10,
			gap = 10,
			items = "start",
			ui.column {
				grow = 1,
				basis = 0,
				min_w = 0,
				gap = 2,
				sheet.title(function()
					local all = read()
					return if all and all.total > 0 then `Comments ({format.count(all.total)})` else "Comments"
				end),
				ui.text { props.name, literal = true, w_full = true, truncate = true, align = "left", text_size = "$type.12.5", color = "$text.secondary" },
			},
			IconButton { id = "comments-close", icon = "close", label = "Close", size = 32, glyph = 16, on_click = close },
		},
		ui.scroll {
			grow = 1,
			basis = 0,
			min_h = 0,
			w_full = true,
			scrollbar = scrollbar(),
			overscroll = "contain",
			ui.switch(function()
				local all = read()
				if all == nil then
					return if late:get() then "lost" else "loading"
				elseif #all.items > 0 then
					return "items"
				end
				return if all.loading then "loading" else "none"
			end, {
				loading = bones,
				lost = function()
					return Note { icon = "warning", title = "The comments did not load", small = true, button = { label = "Try again", on_click = function()
						local now = about:peek()
						if now then
							late:set(false)
							M.open(now.uri, now.name)
						end
					end } }
				end,
				none = function()
					return Note { icon = "chat", title = "No comments yet", small = true }
				end,
				items = function()
					return ui.column {
						w_full = true,
						px = 20,
						pb = 10,
						role = "list",
						label = "Comments",
						ui.each(items, function(item: B.Comment, _index: any, live: State<any>)
							return one(item, live, reply, false)
						end, { w_full = true, key = function(item: B.Comment)
							return item.id
						end }),
						ui.show(function()
							local all = read()
							return all ~= nil and all.more
						end, function()
							return ui.row {
								w_full = true,
								justify = "center",
								py = 8,
								ui.show(function()
									local all = read()
									return all ~= nil and all.loading
								end, function()
									return sheet.busy("Loading more")
								end, function()
									return Button { id = "comments-more", label = "Show more", on_click = function()
										B.send("comments_more")
									end }
								end),
							}
						end),
					}
				end,
			}),
		},
		ui.show(function()
			local all = read()
			return all ~= nil and all.can_comment
		end, function()
			return Write { reply = reply }
		end),
	}
end)

function M.view(): Node
	-- Signed out, there is no one to comment.
	ui.effect(function()
		if B.session:get().status ~= "ready" then
			close()
		end
	end)
	return ui.modal {
		open = function()
			return about:get() ~= nil
		end,
		on_close = close,
		label = "Comments",
		w = 540,
		h = 660,
		max_h = "86%",
		p = 0,
		rounded = 16,
		overflow = "hidden",
		bg = "$app.menu",
		border = 1,
		border_color = "$border",
		shadow = "$shadow.lg",
		build = function()
			local now = about:peek()
			return Sheet { name = if now then now.name else "" }
		end,
	}
end

return M
