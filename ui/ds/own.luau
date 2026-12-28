-- The places that look the same wherever they have a picture, by their
-- kind: a white heart on purple for Liked Songs, and a folder with a note
-- for Local Files. `Cover { own = kind }` draws them.

return {
	liked = { icon = "heart-solid", color = "#5f55c9" },
	["local"] = { icon = "folder-note", color = "#2f7d74" },
} :: { [string]: { icon: string, color: string } }
