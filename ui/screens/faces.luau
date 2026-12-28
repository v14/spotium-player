-- The people of something shared, their pictures lying over each other.

local Cover = require("../ds/cover")

export type Person = { name: string, image: string? }

return function(people: { Person }, size: number, most: number?): Node
	local row: any = { items = "center", shrink = 0, role = "img" }
	local names = {}
	for i, person in people do
		if i > (most or 5) then
			break
		end
		table.insert(names, person.name)
		table.insert(row, ui.div {
			ml = if i == 1 then 0 else -size * 0.28,
			p = 2,
			rounded = size,
			bg = "$app.menu",
			Cover {
				src = function()
					return person.image
				end,
				size = size,
				rounded = size / 2,
				icon = "person",
			},
		})
	end
	row.label = table.concat(names, ", ")
	return ui.row(row)
end
