<?php
declare(strict_types=1);

// The seven days of the week that this day is in, Monday first.
function week_days(string $day): array
{
    $monday = day_after($day, 1 - (int) (new DateTimeImmutable($day))->format('N'));
    return array_map(fn(int $days): string => day_after($monday, $days), range(0, 6));
}

function week_date(array $date, Workspace $space): void
{
    echo '<p class="week-date ' . h(tone($date['team'])) . '">';
    echo '<strong>' . h($date['title']) . '</strong>';
    echo '<span>' . h($space->teams()[$date['team']]['name'] ?? '') . '</span>';
    echo '</p>';
}

// One line: how far it is, what it is, and who owns it. The person's own tasks stand out.
function week_task(array $task, Workspace $space): void
{
    $mine = $task['owner'] === $space->id;
    echo '<li class="week-task ' . h($task['state']) . ($mine ? ' mine' : '') . '" id="task-' . h($task['id']) . '">';
    echo state_label($task['state']);
    echo '<h3>' . task_title($task) . '</h3>';
    echo '<p class="who">';
    if ($task['owner'] !== null) { echo avatar($task['owner'], $space->name($task['owner']), 'small'); }
    echo '<span>' . h($mine ? 'You' : $space->name($task['owner'])) . '</span>';
    echo '</p>';
    echo '</li>';
}
