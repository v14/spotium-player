-- What is pressed with the pointer is pressed with Enter or the space bar.

return function(act: () -> ()): (e: any) -> boolean?
	return function(e)
		if (e.key == "Enter" or e.key == " ") and not (e.cmd or e.ctrl or e.alt) then
			act()
			return true
		end
		return nil
	end
end
