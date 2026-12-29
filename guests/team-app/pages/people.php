<?php
declare(strict_types=1);

$handler = static function (Workspace $space): string
{
    only_links();
    $people = [];
    foreach ($space->members() as $row) {
        $people[$row['person']['id']] ??= $row['person'] + ['teams' => []];
        $people[$row['person']['id']]['teams'][] = $space->teams()[$row['team']];
    }
    uasort($people, fn(array $a, array $b): int => strcoll($a['name'], $b['name']));
    page_heading('People', '', count($people) . ' people in your teams.');
    ?>
    <ul class="people">
        <?php foreach ($people as $id => $person): ?>
        <li id="person-<?= h($id) ?>">
            <?= avatar($id, $person['name'], 'large') ?>
            <div>
                <h2><?= h($person['name']) ?></h2>
                <p><?= h($person['title']) ?></p>
                <p class="chips"><?= implode('', array_map(team_chip(...), $person['teams'])) ?></p>
            </div>
        </li>
        <?php endforeach; ?>
    </ul>
    <?php
    return 'People';
};
return ['menu' => 'People', 'roles' => ['admin', 'member', 'guest'], 'order' => 50, 'handler' => $handler];
