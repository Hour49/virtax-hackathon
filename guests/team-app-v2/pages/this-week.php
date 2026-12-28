<?php
declare(strict_types=1);
$requireLibrary('task-view');
$requireLibrary('week');

$handler = static function (Workspace $space): string
{
    only_links();
    $asked = $_GET['from'] ?? '';
    $days = week_days(is_string($asked) && valid_day($asked) ? $asked : $space->today());
    $today = $space->today();
    $dates = $space->api->items('dates.list');
    $tasks = array_filter($space->api->items('tasks.list'), fn(array $task): bool => $task['due'] !== null);
    $due = array_filter($tasks, fn(array $task): bool => in_array($task['due'], $days, true));
    $open = count(array_filter($due, fn(array $task): bool => $task['state'] !== 'done'));
    $title = in_array($today, $days, true) ? 'This week' : 'Week of ' . day($days[0], $space->now);
    page_heading($title, day($days[0], $space->now) . ' to ' . day($days[6], $space->now),
        $due ? $open . ' of ' . count($due) . ' tasks are still open.' : 'No task is due.');
    ?>
    <p class="top-actions">
        <a class="button quiet" href="/this-week?from=<?= h(day_after($days[0], -7)) ?>">Week before</a>
        <a class="button quiet" href="/this-week?from=<?= h(day_after($days[0], 7)) ?>">Week after</a>
    </p>
    <ol class="week">
        <?php foreach ($days as $day): ?>
        <?php $here = array_filter($dates, fn(array $date): bool => $date['day'] === $day); ?>
        <?php $work = array_filter($due, fn(array $task): bool => $task['due'] === $day); ?>
        <li class="week-day<?= $day === $today ? ' now' : ($day < $today ? ' over' : '') ?>" id="week-<?= h($day) ?>">
            <h2>
                <span><?= h((new DateTimeImmutable($day))->format('l')) ?></span>
                <time datetime="<?= h($day) ?>"><?= h((new DateTimeImmutable($day))->format('j M')) ?></time>
            </h2>
            <div class="week-work">
                <?php foreach ($here as $date) { week_date($date, $space); } ?>
                <?php if ($work): ?>
                <ul>
                    <?php foreach ($work as $task) { week_task($task, $space); } ?>
                </ul>
                <?php endif; ?>
                <?php if (!$here && !$work): ?>
                <p class="muted">Nothing planned</p>
                <?php endif; ?>
            </div>
        </li>
        <?php endforeach; ?>
    </ol>
    <?php
    return $title;
};
return ['menu' => 'This week', 'roles' => ['admin', 'member', 'guest'], 'order' => 5, 'handler' => $handler];
