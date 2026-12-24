<?php
// A page with a fixed amount of work, about a tenth of a second of one processor. `live.sh` puts it into the class
// app and times it: a page that needs hardly any processor doesn't show that somebody else is using it.
for ($i = 0, $x = 'x'; $i < 150_000; $i++) { $x = hash('sha256', $x . str_repeat('y', 1000)); }
echo $x, "\n";
