<?php
declare(strict_types=1);
$requireLibrary('task-view');
$requireLibrary('move-task');
$requireLibrary('feed');

$handler = static function (Workspace $space): string
{
    $errors = [];
    move_task($space, '/', $errors);
    $tasks = $space->api->items('tasks.list');
    $mine = array_filter($tasks, fn(array $task): bool => $task['assignee'] === $space->id && $task['state'] !== 'done');
    $review = array_filter($tasks, fn(array $task): bool => $task['state'] === 'review' && $task['assignee'] !== $space->id);
    $soon = day_after($space->now, 14);
    $dates = array_filter($space->api->items('dates.list'), fn(array $date): bool => $date['day'] >= $space->today() && $date['day'] <= $soon);
    $activity = array_slice($space->api->items('activity.list'), -6);

    errors($errors);
    page_heading('Hello, ' . strtok($space->me['person']['name'], ' '), day($space->now, $space->now));
    ?>
    <div class="columns">
        <div>
            <?php task_list('Your next tasks', array_slice($mine, 0, 5), $space, '/', 'next-tasks'); ?>
            <?php if (!$mine) { empty_state('Nothing is waiting for you', 'A task shows up here when somebody gives it to you.'); } ?>
            <?php task_list('Waiting for a second look', array_slice($review, 0, 5), $space, '', 'waiting'); ?>
        </div>
        <aside>
            <section class="section" id="next-dates">
                <h2>Next two weeks</h2>
                <?php if (!$dates) { empty_state('No dates', 'Nothing is planned in your teams.'); } ?>
                <ul class="agenda">
                    <?php foreach (array_slice($dates, 0, 7) as $date): ?>
                    <li>
                        <time datetime="<?= h($date['day']) ?>"><?= h(day($date['day'], $space->now)) ?></time>
                        <p>
                            <?= h($date['title']) ?>
                            <span class="muted"><?= h($space->teams()[$date['team']]['name'] ?? '') ?></span>
                        </p>
                    </li>
                    <?php endforeach; ?>
                </ul>
            </section>
            <section class="section" id="latest">
                <?php activity_feed($activity, array_column($tasks, 'title', 'id'), $space); ?>
            </section>
        </aside>
    </div>
    <?php
    return 'Home';
};
return ['menu' => 'Home', 'roles' => ['admin', 'member', 'guest'], 'order' => 0, 'handler' => $handler];
