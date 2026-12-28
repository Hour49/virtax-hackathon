<?php
declare(strict_types=1);
$requireLibrary('calendar');

$handler = static function (Workspace $space): string
{
    only_links();
    $month = $_GET['month'] ?? '';
    if (!is_string($month) || !valid_day($month . '-01')) { $month = substr($space->now, 0, 7); }
    $first = new DateTimeImmutable($month . '-01');
    $entries = calendar_entries($space->api->items('dates.list'), $space->api->items('tasks.list'));
    ?>
    <div class="heading-row">
        <?php page_heading($first->format('F Y'), 'Calendar'); ?>
        <div class="actions">
            <a class="button quiet" href="/calendar?month=<?= h($first->modify('-1 month')->format('Y-m')) ?>">Earlier</a>
            <a class="button quiet" href="/calendar?month=<?= h($first->modify('+1 month')->format('Y-m')) ?>">Later</a>
            <?php if ($space->working_teams()): ?>
            <a class="button" href="/new-date">New date</a>
            <?php endif; ?>
        </div>
    </div>
    <ol class="month">
        <?php foreach (month_days($month) as $day): ?>
        <?php $class = (str_starts_with($day, $month) ? '' : ' outside') . ($day === $space->today() ? ' today' : '') . (isset($entries[$day]) ? '' : ' free'); ?>
        <li class="day<?= h($class) ?>" id="day-<?= h($day) ?>">
            <h2>
                <span class="weekday"><?= h((new DateTimeImmutable($day))->format('D')) ?></span>
                <time datetime="<?= h($day) ?>"><?= h((new DateTimeImmutable($day))->format('j')) ?></time>
            </h2>
            <ul>
                <?php foreach ($entries[$day] ?? [] as $entry): ?>
                <li class="entry <?= h(tone($entry['team']) . ' ' . $entry['kind']) ?>">
                    <?php if ($entry['task'] !== null): ?>
                    <a href="/task?id=<?= h($entry['task']) ?>"><?= h($entry['title']) ?></a>
                    <?php else: ?>
                    <strong><?= h($entry['title']) ?></strong>
                    <?php endif; ?>
                    <span><?= h($space->teams()[$entry['team']]['name'] ?? '') ?></span>
                </li>
                <?php endforeach; ?>
            </ul>
        </li>
        <?php endforeach; ?>
    </ol>
    <?php
    return $first->format('F Y');
};
return ['menu' => 'Calendar', 'roles' => ['admin', 'member', 'guest'], 'order' => 30, 'handler' => $handler];
