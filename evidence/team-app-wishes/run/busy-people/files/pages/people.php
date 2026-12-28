<?php
declare(strict_types=1);

$handler = static function (Workspace $space): string
{
    only_links();
    $people = [];
    foreach ($space->members() as $row) {
        $people[$row['person']['id']] ??= $row['person'] + ['teams' => [], 'open' => 0, 'late' => 0];
        $people[$row['person']['id']]['teams'][] = $space->teams()[$row['team']];
    }
    foreach ($space->api->items('tasks.list') as $task) {
        $who = $task['assignee'];
        if ($who === null || $task['state'] === 'done' || !isset($people[$who])) { continue; }
        $people[$who]['open']++;
        if ($task['due'] !== null && $task['due'] < $space->today()) { $people[$who]['late']++; }
    }
    // The most open tasks first, and the same number by name.
    uasort($people, fn(array $a, array $b): int => ($b['open'] <=> $a['open']) ?: strcoll($a['name'], $b['name']));
    page_heading('People', '', count($people) . ' people in your teams.');
    ?>
    <ul class="people">
        <?php foreach ($people as $id => $person): ?>
        <li id="person-<?= h($id) ?>">
            <?= avatar($id, $person['name'], 'large') ?>
            <div>
                <h2><?= h($person['name']) ?></h2>
                <p><?= h($person['title']) ?></p>
                <p><?= h($person['open'] . ' open, ' . $person['late'] . ' late') ?></p>
                <p class="chips"><?= implode('', array_map(team_chip(...), $person['teams'])) ?></p>
            </div>
        </li>
        <?php endforeach; ?>
    </ul>
    <?php
    return 'People';
};
return ['menu' => 'People', 'roles' => ['admin', 'member', 'guest'], 'order' => 50, 'handler' => $handler];
