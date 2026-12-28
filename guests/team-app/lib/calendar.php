<?php
declare(strict_types=1);

// All days of the weeks that a month touches, Monday first. $month is 2026-12.
function month_days(string $month): array
{
    $first = new DateTimeImmutable($month . '-01');
    $day = $first->modify('-' . ((int) $first->format('N') - 1) . ' days');
    $days = [];
    do {
        $days[] = $day->format('Y-m-d');
        $day = $day->modify('+1 day');
    } while ($day->format('Y-m') === $month || $day->format('N') !== '1');
    return $days;
}

function date_kind(string $kind): string
{
    return ['meeting' => 'Meeting', 'release' => 'Release', 'holiday' => 'Holiday', 'other' => 'Other'][$kind] ?? $kind;
}

// Everything on each day: day => list of kind, title, team, and the task's id for a task.
function calendar_entries(array $dates, array $tasks): array
{
    $entries = [];
    foreach ($dates as $date) {
        $entries[$date['day']][] = ['kind' => $date['kind'], 'title' => $date['title'], 'team' => $date['team'], 'task' => null, 'id' => $date['id']];
    }
    foreach ($tasks as $task) {
        if ($task['due'] === null) { continue; }
        $kind = $task['state'] === 'done' ? 'task finished' : 'task';
        $entries[$task['due']][] = ['kind' => $kind, 'title' => $task['title'], 'team' => $task['team'], 'task' => $task['id'], 'id' => $task['id']];
    }
    ksort($entries);
    return $entries;
}
