<?php
declare(strict_types=1);
$requireLibrary('task-view');

$handler = static function (Workspace $space): string
{
    only_links();
    $tasks = $space->api->items('tasks.list');
    page_heading('Projects');
    foreach ($space->teams() as $id => $team):
        $projects = array_filter($space->projects(), fn(array $project): bool => $project['team'] === $id);
        ?>
        <section class="section" id="projects-<?= h($id) ?>">
            <div class="section-head">
                <h2><?= h($team['name']) ?></h2>
                <?php if ($space->is_admin($id)): ?>
                <a href="/new-project?team=<?= h($id) ?>">New project</a>
                <?php endif; ?>
            </div>
            <?php if (!$projects) { empty_state('No projects yet', 'An admin of the team can start one.'); } ?>
            <ul class="tiles">
                <?php foreach ($projects as $project): ?>
                <li class="tile <?= h(tone($id)) ?>" id="project-<?= h($project['id']) ?>">
                    <h3>
                        <a href="/board?project=<?= h($project['id']) ?>"><?= h($project['name']) ?></a>
                    </h3>
                    <p><?= h($project['summary']) ?></p>
                    <?php state_bar(array_filter($tasks, fn(array $task): bool => $task['project'] === $project['id'])); ?>
                </li>
                <?php endforeach; ?>
            </ul>
        </section>
        <?php
    endforeach;
    return 'Projects';
};
return ['menu' => 'Projects', 'roles' => ['admin', 'member', 'guest'], 'order' => 20, 'handler' => $handler];
