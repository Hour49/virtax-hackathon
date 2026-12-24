<?php
// Wish 1, line 2: two tasks with one deadline, one of them handed in. Three versions of the same wish, each in a file beside this one:
// ten-wishes.php (../run/wish-01), film-release-1.php (evidence/first-test-2/run/wish-01/build-1) and film-release-2.php (the answer of the AI in
// run 5 of golden path 2, #162: golden-2-2026-12-24-124332-answers/bd055402...json). Output: raw/same-deadline.txt.
// docker run --rm --network none -v FOLDER:/t:ro <the PHP image of guests/class-app/Dockerfile> php /t/same-deadline.php
class PageError extends Exception {}
class DataApi { function __construct(public array $a, public array $s) {} function assignments($q=[]) { return $this->a; } function submissions($q=[]) { return $this->s; } }
function h($v) { return htmlspecialchars((string) $v); } function when($v) { return $v; } function badge($t) {}
function work_status($a, $s, $n) { return ''; } function people($me) { return []; } function class_name($me, $id) { return '7a'; }
$_SERVER['REQUEST_METHOD'] = 'GET';
$me = ['now' => '2026-12-25T09:00:00Z', 'classes' => [['id' => 'c', 'name' => '7a', 'pupils' => [['id' => 'p', 'name' => 'The pupil']]]], 'person' => ['id' => 't', 'name' => 'T', 'role' => 'teacher'], 'contacts' => [], 'children' => []];
$task = fn($id, $day) => ['id' => $id, 'class' => 'c', 'title' => "Task $id", 'deadline' => "2026-12-{$day}T16:00:00Z", 'due_at' => "2026-12-{$day}T16:00:00Z"];
$tasks = [$task(4, 21), $task(5, 24), $task(6, 24)];
foreach (['ten-wishes', 'film-release-1', 'film-release-2'] as $version) {
    $handler = (require __DIR__ . "/$version.php")['handler'];
    foreach (['nothing' => null, 'task 5, set first' => 5, 'task 6, set second' => 6] as $what => $id) {
        $s = $id ? [['id' => 1, 'assignment' => $id, 'pupil' => 'p', 'work' => 'w', 'submitted_at' => '2026-12-24T10:00:00Z']] : [];
        ob_start(); $handler(new DataApi($tasks, $s), $me); $page = ob_get_clean();
        preg_match_all('/Task \d/', $page, $m);
        echo str_pad($version, 15), ' missed 4 (21 Dec), 5 and 6 are due 24 Dec, handed in: ', str_pad($what, 20), str_contains($page, 'The pupil') ? 'on the list with ' . implode(', ', $m[0]) : 'NOT on the list', "\n";
    }
}
