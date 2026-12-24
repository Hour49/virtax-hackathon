<?php // a fixed amount of work, about 100 ms of one processor
$n = (int) ($_GET['n'] ?? 1000); $x = 'x';
for ($i = 0; $i < $n; $i++) { $x = hash('sha256', $x . str_repeat('y', 1000)); }
$t = getrusage(); echo $x, "\n";
