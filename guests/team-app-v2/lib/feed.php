<?php
declare(strict_types=1);

// The newest first, under a heading for each day. $titles is task id => title.
function activity_feed(array $activity, array $titles, Workspace $space): void
{
    $states = ['todo' => 'To do', 'doing' => 'Doing', 'review' => 'In review', 'done' => 'Done'];
    $words = ['created' => 'added', 'moved' => 'moved', 'assigned' => 'changed who does', 'commented' => 'wrote about'];
    $day = '';
    foreach (array_reverse($activity) as $entry) {
        $on = substr($entry['at'], 0, 10);
        if ($on !== $day) {
            if ($day !== '') {
                echo '</ol>';
                echo '</section>';
            }
            $day = $on;
            echo '<section class="feed-day">';
            echo '<h2>' . h($on === $space->today() ? 'Today' : day($on, $space->now)) . '</h2>';
            echo '<ol class="feed">';
        }
        $name = $space->name($entry['person']);
        echo '<li>';
        echo avatar($entry['person'], $name, 'small');
        echo '<p>';
        echo '<strong>' . h($name) . '</strong> ' . h($words[$entry['what']] ?? 'changed') . ' ';
        echo '<a href="/task?id=' . h($entry['task']) . '">' . h($titles[$entry['task']] ?? 'a task') . '</a>';
        if ($entry['to'] !== null) { echo ' to ' . h($states[$entry['to']] ?? $entry['to']); }
        echo '</p>';
        echo '<time datetime="' . h($entry['at']) . '">' . h(substr($entry['at'], 11, 5)) . '</time>';
        echo '</li>';
    }
    if ($day !== '') {
        echo '</ol>';
        echo '</section>';
    }
}
