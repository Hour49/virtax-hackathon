<?php
declare(strict_types=1);

function find_assignment(DataApi $api, ?int $id): array
{
    foreach ($api->assignments() as $assignment) {
        if ($assignment['id'] === $id) { return $assignment; }
    }
    throw new PageError('This assignment is not available. Open Assignments to find your work.', 404);
}

function render_assignment_heading(array $assignment, array $me): void
{
    ?>
    <header class="assignment-heading">
        <p class="eyebrow">CLASS <?= h(class_name($me, $assignment['class'])) ?></p>
        <h1><?= h($assignment['title']) ?></h1>
    </header>
    <?php
}

function render_assignment_overview(array $assignment, array $submissions, array $me): void
{
    ?>
    <div class="assignment-overview">
        <section class="panel instructions-panel" aria-labelledby="instructions-heading">
            <h2 id="instructions-heading">Instructions</h2>
            <p class="prose"><?= h($assignment['instructions']) ?></p>
        </section>
        <section class="panel due-panel" aria-labelledby="due-heading">
            <h2 id="due-heading">Due date and time</h2>
            <p class="due-time">
                <time datetime="<?= h($assignment['due_at']) ?>"><?= h(when($assignment['due_at'])) ?></time>
            </p>
            <?php if ($me['person']['role'] === 'pupil'): ?>
                <?php badge(work_status($assignment, $submissions[0] ?? null, $me['now'])); ?>
            <?php else: ?>
                <p><?= count($submissions) ?> handed in<?= $me['person']['role'] === 'parent' ? ' by your children' : '' ?></p>
            <?php endif; ?>
            <?php if ($me['person']['role'] === 'teacher'): ?>
                <p class="section">
                    <a class="button" href="/submissions?assignment=<?= h($assignment['id']) ?>">View hand-ins</a>
                </p>
            <?php endif; ?>
        </section>
    </div>
    <?php
}

function render_submitted_work(array $assignment, array $submissions, array $me): void
{
    if ($me['person']['role'] === 'parent') {
        render_children_work($assignment, $submissions, $me);
        return;
    }
    $names = people($me);
    foreach ($submissions as $submission) {
        ?>
        <section class="panel section" id="submission-<?= h($submission['id']) ?>">
            <h2>Work from <?= h($names[$submission['pupil']]) ?></h2>
            <?php badge(work_status($assignment, $submission, $me['now'])); ?>
            <p class="muted"><?= h(when($submission['submitted_at'])) ?></p>
            <p class="prose"><?= h($submission['work']) ?></p>
        </section>
        <?php
    }
}

function render_children_work(array $assignment, array $submissions, array $me): void
{
    $class = current(array_filter($me['classes'], fn(array $c): bool => $c['id'] === $assignment['class']));
    $children = array_column($me['children'], 'id');
    foreach ($class['pupils'] as $child) {
        if (!in_array($child['id'], $children, true)) { continue; }
        $work = current(array_filter($submissions, fn(array $s): bool => $s['pupil'] === $child['id'])) ?: null;
        ?>
        <section class="panel section" id="person-<?= h($child['id']) ?>">
            <h2>Work from <?= h($child['name']) ?></h2>
            <?php badge(work_status($assignment, $work, $me['now'])); ?>
            <?php if ($work): ?>
                <div id="submission-<?= h($work['id']) ?>">
                    <p class="muted"><?= h(when($work['submitted_at'])) ?></p>
                    <p class="prose"><?= h($work['work']) ?></p>
                </div>
            <?php endif; ?>
        </section>
        <?php
    }
}

function render_hand_in(array $assignment, array $errors, string $now): void
{
    ?>
    <section class="panel section hand-in-panel">
        <h2>Hand in work</h2>
        <p>Write your answer below. Once handed in, it cannot be changed.</p>
        <?php if ($assignment['due_at'] < $now): ?>
            <p class="notice">The due date and time has passed. You can still hand in your work.</p>
        <?php endif; ?>
        <?php form_start('/assignment?id=' . $assignment['id']); ?>
            <?php field('work', 'Work', $errors, 'textarea', 16384); ?>
            <button type="submit">Hand in</button>
        </form>
    </section>
    <?php
}
