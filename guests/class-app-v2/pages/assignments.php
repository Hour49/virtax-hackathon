<?php
declare(strict_types=1);
require_once __DIR__ . '/../lib/page-error.php';

function assignments_page(DataApi $api, array $me): string
{
    if ($_SERVER['REQUEST_METHOD'] !== 'GET') {
        http_response_code(405);
        throw new PageFailure('Open this page using a link.');
    }
    $class = $_GET['class'] ?? '';
    if (!is_string($class) || ($class !== '' && !in_array($class, array_column($me['classes'], 'id'), true))) {
        throw new DataFailure(true, false);
    }
    $assignments = $api->assignments($class === '' ? [] : ['class' => $class]);
    $submissions = $api->submissions();
    ?>
    <p class="eyebrow">SCHOOLWORK</p>
    <h1>Assignments</h1>
    <p class="lead">One task at a time. Open an assignment for the instructions and hand-ins.</p>
    <?php if (count($me['classes']) > 1): ?>
        <div class="filters" aria-label="Classes">
            <a href="/assignments" <?= $class === '' ? 'aria-current="true"' : '' ?>>All classes</a>
            <?php foreach ($me['classes'] as $c): ?>
                <a href="/assignments?class=<?= h($c['id']) ?>" <?= $class === $c['id'] ? 'aria-current="true"' : '' ?>>
                    Class <?= h($c['name']) ?>
                </a>
            <?php endforeach; ?>
        </div>
    <?php endif; ?>
    <?php if (!$assignments): ?>
        <div class="empty">
            <h2>No assignments yet</h2>
            <p>There is no work to show for this class.</p>
        </div>
    <?php endif; ?>
    <ul class="cards assignment-list">
        <?php foreach ($assignments as $assignment): ?>
            <li class="panel" id="assignment-<?= h($assignment['id']) ?>">
                <div class="record-meta">
                    <span>Class <?= h(class_name($me, $assignment['class'])) ?></span>
                    <span>Due date and time: <?= h(when($assignment['due_at'])) ?></span>
                </div>
                <h2>
                    <a href="/assignment?id=<?= h($assignment['id']) ?>"><?= h($assignment['title']) ?></a>
                </h2>
                <?php if ($me['person']['role'] === 'pupil'): ?>
                    <?php $work = current(array_filter($submissions, fn(array $s): bool => $s['assignment'] === $assignment['id'])) ?: null; ?>
                    <?php badge(work_status($assignment, $work, $me['now'])); ?>
                <?php else: ?>
                    <?php $count = count(array_filter($submissions, fn(array $s): bool => $s['assignment'] === $assignment['id'])); ?>
                    <p class="muted"><?= $count ?> handed in<?= $me['person']['role'] === 'parent' ? ' by your children' : '' ?></p>
                <?php endif; ?>
            </li>
        <?php endforeach; ?>
    </ul>
    <?php
    return 'Assignments';
}
return ['menu' => 'Assignments', 'roles' => ['pupil', 'teacher', 'parent'], 'order' => 10, 'handler' => 'assignments_page'];
