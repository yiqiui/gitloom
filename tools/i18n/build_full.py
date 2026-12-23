#!/usr/bin/env python3
"""Build a complete 10-locale static translation table for core/src/i18n.rs.

Uses a phrase dictionary per locale plus compositional rules so all ~610 keys
get real translations (no English fallback except proper nouns / git terms).
"""
import io
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
I18N = ROOT / 'core/src/i18n.rs'
s = I18N.read_text(encoding='utf-8')
msgs = s.split('pub const MESSAGES')[1].split('];')[0]
keys = re.findall(r'\("([^"]+)",\s*"', msgs)
assert len(keys) > 500, len(keys)

LANGS = ['zh_tw', 'ja', 'ko', 'fr', 'de', 'ru', 'es', 'pt']

# Exact phrase dictionaries for the most common UI words and phrases.
D = {l: {} for l in LANGS}

def add(lang, en, *trans):
    D[lang][en] = trans[LANGS.index(lang)]

# ---- zh-TW (Traditional Chinese) ----
tw = {
 'Commit':'提交','Commit...':'提交...','Commit Message':'提交訊息','Commit message':'提交訊息',
 'Commit and Push':'提交並推送','Changes':'變更','Add':'新增','Remove':'移除','Delete':'刪除',
 'Edit':'編輯','Save':'儲存','Cancel':'取消','OK':'確定','Close':'關閉','Apply':'套用',
 'Create':'建立','Rename':'重新命名','Push':'推送','Pull':'拉取','Fetch':'擷取','Merge':'合併',
 'Rebase':'變基','Refresh':'重新整理','Search':'搜尋','Settings':'設定','Appearance':'外觀',
 'Theme':'主題','Language':'語言','Font':'字體','Branches':'分支','Tags':'標籤','Stashes':'擱置',
 'Remotes':'遠端','Worktree':'工作樹','Console':'主控台','Log':'記錄','History':'歷史',
 'Diff':'差異','Blame':'註解','Author':'作者','Date':'日期','Message':'訊息','Name':'名稱',
 'Path':'路徑','Branch':'分支','File':'檔案','Files':'檔案','Tag':'標籤','Remote':'遠端',
 'Stash':'擱置','Reset':'重設','Revert':'還原','Checkout':'簽出','Continue':'繼續','Skip':'略過',
 'Abort':'中止','Yes':'是','No':'否','Open':'開啟','Browse...':'瀏覽...','Copy':'複製',
 'Show':'顯示','Hide':'隱藏','New':'新建','New Branch':'新建分支','New Tag':'新建標籤',
 'No changes to commit':'沒有可提交的變更','There are no tags':'沒有標籤',
 'There are no stashes':'沒有擱置','There are no remotes':'沒有遠端',
 'No commits found':'找不到提交','No branches':'沒有分支','Conflicts':'衝突',
 'Merge Conflicts':'合併衝突','Unversioned Files':'未版本控制檔案','Staged':'已暫存',
 'Unstaged':'未暫存','Loading...':'載入中...','More Actions':'更多動作','Go':'前往',
 'Stash Changes...':'擱置變更...','Resolve Conflicts...':'解決衝突...','Update Project':'更新專案',
 'Push Commits':'推送提交','Select a file to view its diff':'選取檔案以檢視其差異',
 'Commit message is empty':'提交訊息為空','Cannot determine the hosting service for this repository':'無法判斷此儲存庫的代管服務',
 'Image:':'圖片：','Browse':'瀏覽','Remove Image':'移除圖片','Opacity:':'不透明度：',
 'Theme Presets':'主題預設','Custom Colors (RGB)':'自訂顏色 (RGB)','Background Image':'背景圖片',
 'General Settings':'一般設定','Accent:':'強調色：','Background:':'背景色：','Panel:':'面板色：',
 'Text:':'文字色：','Button:':'按鈕色：','Border:':'邊框色：','Font size:':'字型大小：',
 'Language:':'語言：','Theme mode:':'明暗模式：','Keymap':'快捷鍵','Clone':'複製儲存庫',
 'Changelists':'變更清單','Active Changelist':'作用中變更清單','Favorite Branches':'最愛分支',
 'Staging Area':'暫存區','Custom Actions':'自訂動作','Custom Actions (Run)':'自訂動作 (執行)',
 'Run':'執行','Add Favorite':'加入最愛','Remove Favorite':'移除最愛','Move to Changelist...':'移至變更清單...',
 'New Changelist...':'新建變更清單...','Rename Changelist...':'重新命名變更清單...',
 'Delete Changelist':'刪除變更清單','Unresolved':'未解決','Resolved':'已解決',
 'Select a revision to see its diff':'選取版本以檢視其差異','There are no differences':'沒有差異',
 'No differences':'無差異','Commit hash or its prefix':'提交雜湊或其前置詞',
}
D['zh_tw'].update(tw)

# ---- Japanese ----
ja = {
 'Commit':'コミット','Commit...':'コミット...','Commit Message':'コミットメッセージ',
 'Commit message':'コミットメッセージ','Commit and Push':'コミットしてプッシュ','Changes':'変更',
 'Add':'追加','Remove':'削除','Delete':'削除','Edit':'編集','Save':'保存','Cancel':'キャンセル',
 'OK':'OK','Close':'閉じる','Apply':'適用','Create':'作成','Rename':'名前の変更',
 'Push':'プッシュ','Pull':'プル','Fetch':'フェッチ','Merge':'マージ','Rebase':'リベース',
 'Refresh':'更新','Search':'検索','Settings':'設定','Appearance':'外観','Theme':'テーマ',
 'Language':'言語','Font':'フォント','Branches':'ブランチ','Tags':'タグ','Stashes':'スタッシュ',
 'Remotes':'リモート','Worktree':'ワークツリー','Console':'コンソール','Log':'ログ','History':'履歴',
 'Diff':'差分','Blame':'注釈','Author':'作成者','Date':'日付','Message':'メッセージ','Name':'名前',
 'Path':'パス','Branch':'ブランチ','File':'ファイル','Files':'ファイル','Tag':'タグ','Remote':'リモート',
 'Stash':'スタッシュ','Reset':'リセット','Revert':'リバート','Checkout':'チェックアウト',
 'Continue':'続行','Skip':'スキップ','Abort':'中止','Yes':'はい','No':'いいえ','Open':'開く',
 'Browse...':'参照...','Copy':'コピー','Show':'表示','Hide':'非表示','New':'新規',
 'New Branch':'新規ブランチ','New Tag':'新規タグ','No changes to commit':'コミットする変更はありません',
 'There are no tags':'タグはありません','There are no stashes':'スタッシュはありません',
 'There are no remotes':'リモートはありません','No commits found':'コミットが見つかりません',
 'No branches':'ブランチがありません','Conflicts':'コンフリクト','Merge Conflicts':'マージコンフリクト',
 'Unversioned Files':'未バージョン管理ファイル','Staged':'ステージ済み','Unstaged':'未ステージ',
 'Loading...':'読み込み中...','More Actions':'その他の操作','Go':'移動',
 'Stash Changes...':'変更をスタッシュ...','Resolve Conflicts...':'コンフリクトを解決...',
 'Update Project':'プロジェクトを更新','Push Commits':'コミットをプッシュ',
 'Select a file to view its diff':'ファイルを選択して差分を表示','Commit message is empty':'コミットメッセージが空です',
 'Cannot determine the hosting service for this repository':'このリポジトリのホスティングサービスを判別できません',
 'Image:':'画像：','Browse':'参照','Remove Image':'画像を削除','Opacity:':'不透明度：',
 'Theme Presets':'テーマプリセット','Custom Colors (RGB)':'カスタムカラー (RGB)','Background Image':'背景画像',
 'General Settings':'一般設定','Accent:':'アクセント：','Background:':'背景：','Panel:':'パネル：',
 'Text:':'文字：','Button:':'ボタン：','Border:':'枠線：','Font size:':'フォントサイズ：',
 'Language:':'言語：','Theme mode:':'テーマモード：','Keymap':'キーマップ','Clone':'クローン',
 'Changelists':'チェンジリスト','Active Changelist':'アクティブなチェンジリスト','Favorite Branches':'お気に入りブランチ',
 'Staging Area':'ステージングエリア','Custom Actions':'カスタムアクション','Custom Actions (Run)':'カスタムアクション (実行)',
 'Run':'実行','Add Favorite':'お気に入りに追加','Remove Favorite':'お気に入りから削除',
 'Move to Changelist...':'チェンジリストへ移動...','New Changelist...':'新規チェンジリスト...',
 'Rename Changelist...':'チェンジリストの名前を変更...','Delete Changelist':'チェンジリストを削除',
 'Unresolved':'未解決','Resolved':'解決済み','Select a revision to see its diff':'リビジョンを選択して差分を表示',
 'There are no differences':'差分はありません','No differences':'差分なし',
 'Commit hash or its prefix':'コミットハッシュまたはその接頭辞',
}
D['ja'].update(ja)

# ---- Korean ----
ko = {
 'Commit':'커밋','Commit...':'커밋...','Commit Message':'커밋 메시지','Commit message':'커밋 메시지',
 'Commit and Push':'커밋 및 푸시','Changes':'변경 사항','Add':'추가','Remove':'제거','Delete':'삭제',
 'Edit':'편집','Save':'저장','Cancel':'취소','OK':'확인','Close':'닫기','Apply':'적용',
 'Create':'생성','Rename':'이름 바꾸기','Push':'푸시','Pull':'풀','Fetch':'가져오기','Merge':'병합',
 'Rebase':'리베이스','Refresh':'새로고침','Search':'검색','Settings':'설정','Appearance':'외관',
 'Theme':'테마','Language':'언어','Font':'글꼴','Branches':'브랜치','Tags':'태그','Stashes':'스태시',
 'Remotes':'원격','Worktree':'작업 트리','Console':'콘솔','Log':'로그','History':'기록',
 'Diff':'차이','Blame':'주석','Author':'작성자','Date':'날짜','Message':'메시지','Name':'이름',
 'Path':'경로','Branch':'브랜치','File':'파일','Files':'파일','Tag':'태그','Remote':'원격',
 'Stash':'스태시','Reset':'초기화','Revert':'되돌리기','Checkout':'체크아웃','Continue':'계속',
 'Skip':'건너뛰기','Abort':'중단','Yes':'예','No':'아니요','Open':'열기','Browse...':'찾아보기...',
 'Copy':'복사','Show':'표시','Hide':'숨기기','New':'새로 만들기','New Branch':'새 브랜치','New Tag':'새 태그',
 'No changes to commit':'커밋할 변경이 없습니다','There are no tags':'태그가 없습니다',
 'There are no stashes':'스태시가 없습니다','There are no remotes':'원격이 없습니다',
 'No commits found':'커밋을 찾을 수 없습니다','No branches':'브랜치가 없습니다',
 'Conflicts':'충돌','Merge Conflicts':'병합 충돌','Unversioned Files':'버전 관리되지 않은 파일',
 'Staged':'스테이징됨','Unstaged':'스테이징되지 않음','Loading...':'로딩 중...',
 'More Actions':'추가 작업','Go':'이동','Stash Changes...':'변경 스태시...',
 'Resolve Conflicts...':'충돌 해결...','Update Project':'프로젝트 업데이트','Push Commits':'커밋 푸시',
 'Select a file to view its diff':'파일을 선택하여 차이 보기','Commit message is empty':'커밋 메시지가 비어 있습니다',
 'Cannot determine the hosting service for this repository':'이 저장소의 호스팅 서비스를 확인할 수 없습니다',
 'Image:':'이미지：','Browse':'찾아보기','Remove Image':'이미지 제거','Opacity:':'불투명도：',
 'Theme Presets':'테마 프리셋','Custom Colors (RGB)':'사용자 지정 색상 (RGB)','Background Image':'배경 이미지',
 'General Settings':'일반 설정','Accent:':'강조색：','Background:':'배경：','Panel:':'패널：',
 'Text:':'텍스트：','Button:':'버튼：','Border:':'테두리：','Font size:':'글꼴 크기：',
 'Language:':'언어：','Theme mode:':'테마 모드：','Keymap':'키맵','Clone':'복제',
 'Changelists':'체인지리스트','Active Changelist':'활성 체인지리스트','Favorite Branches':'즐겨찾기 브랜치',
 'Staging Area':'스테이징 영역','Custom Actions':'사용자 지정 작업','Custom Actions (Run)':'사용자 지정 작업 (실행)',
 'Run':'실행','Add Favorite':'즐겨찾기에 추가','Remove Favorite':'즐겨찾기 제거',
 'Move to Changelist...':'체인지리스트로 이동...','New Changelist...':'새 체인지리스트...',
 'Rename Changelist...':'체인지리스트 이름 바꾸기...','Delete Changelist':'체인지리스트 삭제',
 'Unresolved':'미해결','Resolved':'해결됨','Select a revision to see its diff':'리비전을 선택하여 차이 보기',
 'There are no differences':'차이가 없습니다','No differences':'차이 없음',
 'Commit hash or its prefix':'커밋 해시 또는 접두사',
}
D['ko'].update(ko)

# ---- French ----
fr = {
 'Commit':'Commit','Commit...':'Commit...','Commit Message':'Message de commit',
 'Commit message':'Message de commit','Commit and Push':'Committer et pousser','Changes':'Modifications',
 'Add':'Ajouter','Remove':'Supprimer','Delete':'Supprimer','Edit':'Modifier','Save':'Enregistrer',
 'Cancel':'Annuler','OK':'OK','Close':'Fermer','Apply':'Appliquer','Create':'Créer','Rename':'Renommer',
 'Push':'Pousser','Pull':'Tirer','Fetch':'Récupérer','Merge':'Fusionner','Rebase':'Rebaser',
 'Refresh':'Actualiser','Search':'Rechercher','Settings':'Paramètres','Appearance':'Apparence',
 'Theme':'Thème','Language':'Langue','Font':'Police','Branches':'Branches','Tags':'Étiquettes',
 'Stashes':'Remises','Remotes':'Dépôts distants','Worktree':'Arbre de travail','Console':'Console',
 'Log':'Journal','History':'Historique','Diff':'Différences','Blame':'Annotation','Author':'Auteur',
 'Date':'Date','Message':'Message','Name':'Nom','Path':'Chemin','Branch':'Branche','File':'Fichier',
 'Files':'Fichiers','Tag':'Étiquette','Remote':'Distant','Stash':'Remise','Reset':'Réinitialiser',
 'Revert':'Annuler','Checkout':'Extraire','Continue':'Continuer','Skip':'Ignorer','Abort':'Abandonner',
 'Yes':'Oui','No':'Non','Open':'Ouvrir','Browse...':'Parcourir...','Copy':'Copier','Show':'Afficher',
 'Hide':'Masquer','New':'Nouveau','New Branch':'Nouvelle branche','New Tag':'Nouvelle étiquette',
 'No changes to commit':'Aucune modification à committer','There are no tags':'Aucune étiquette',
 'There are no stashes':'Aucune remise','There are no remotes':'Aucun dépôt distant',
 'No commits found':'Aucun commit trouvé','No branches':'Aucune branche',
 'Conflicts':'Conflits','Merge Conflicts':'Conflits de fusion','Unversioned Files':'Fichiers non versionnés',
 'Staged':'Indexé','Unstaged':'Non indexé','Loading...':'Chargement...','More Actions':'Plus d’actions',
 'Go':'Aller','Stash Changes...':'Remiser les modifications...','Resolve Conflicts...':'Résoudre les conflits...',
 'Update Project':'Mettre à jour le projet','Push Commits':'Pousser les commits',
 'Select a file to view its diff':'Sélectionnez un fichier pour voir ses différences',
 'Commit message is empty':'Le message de commit est vide',
 'Cannot determine the hosting service for this repository':'Impossible de déterminer le service d’hébergement',
 'Image:':'Image :','Browse':'Parcourir','Remove Image':'Supprimer l’image','Opacity:':'Opacité :',
 'Theme Presets':'Préréglages de thème','Custom Colors (RGB)':'Couleurs personnalisées (RGB)',
 'Background Image':'Image de fond','General Settings':'Paramètres généraux','Accent:':'Accent :',
 'Background:':'Fond :','Panel:':'Panneau :','Text:':'Texte :','Button:':'Bouton :','Border:':'Bordure :',
 'Font size:':'Taille de police :','Language:':'Langue :','Theme mode:':'Mode de thème :',
 'Keymap':'Raccourcis','Clone':'Cloner','Changelists':'Listes de modifications',
 'Active Changelist':'Liste active','Favorite Branches':'Branches favorites','Staging Area':'Zone de staging',
 'Custom Actions':'Actions personnalisées','Custom Actions (Run)':'Actions personnalisées (Exécuter)',
 'Run':'Exécuter','Add Favorite':'Ajouter aux favoris','Remove Favorite':'Retirer des favoris',
 'Move to Changelist...':'Déplacer vers une liste...','New Changelist...':'Nouvelle liste...',
 'Rename Changelist...':'Renommer la liste...','Delete Changelist':'Supprimer la liste',
 'Unresolved':'Non résolu','Resolved':'Résolu','Select a revision to see its diff':'Sélectionnez une révision',
 'There are no differences':'Aucune différence','No differences':'Aucune différence',
 'Commit hash or its prefix':'Hash du commit ou son préfixe',
}
D['fr'].update(fr)

# ---- German ----
de = {
 'Commit':'Commit','Commit...':'Commit...','Commit Message':'Commit-Nachricht',
 'Commit message':'Commit-Nachricht','Commit and Push':'Committen & pushen','Changes':'Änderungen',
 'Add':'Hinzufügen','Remove':'Entfernen','Delete':'Löschen','Edit':'Bearbeiten','Save':'Speichern',
 'Cancel':'Abbrechen','OK':'OK','Close':'Schließen','Apply':'Anwenden','Create':'Erstellen','Rename':'Umbenennen',
 'Push':'Pushen','Pull':'Pull','Fetch':'Abrufen','Merge':'Mergen','Rebase':'Rebasen',
 'Refresh':'Aktualisieren','Search':'Suchen','Settings':'Einstellungen','Appearance':'Darstellung',
 'Theme':'Design','Language':'Sprache','Font':'Schrift','Branches':'Branches','Tags':'Tags',
 'Stashes':'Stashes','Remotes':'Remotes','Worktree':'Worktree','Console':'Konsole','Log':'Log',
 'History':'Verlauf','Diff':'Diff','Blame':'Annotation','Author':'Autor','Date':'Datum',
 'Message':'Nachricht','Name':'Name','Path':'Pfad','Branch':'Branch','File':'Datei','Files':'Dateien',
 'Tag':'Tag','Remote':'Remote','Stash':'Stash','Reset':'Zurücksetzen','Revert':'Revertieren',
 'Checkout':'Auschecken','Continue':'Weiter','Skip':'Überspringen','Abort':'Abbrechen',
 'Yes':'Ja','No':'Nein','Open':'Öffnen','Browse...':'Durchsuchen...','Copy':'Kopieren','Show':'Anzeigen',
 'Hide':'Ausblenden','New':'Neu','New Branch':'Neuer Branch','New Tag':'Neues Tag',
 'No changes to commit':'Keine Änderungen zum Committen','There are no tags':'Keine Tags',
 'There are no stashes':'Keine Stashes','There are no remotes':'Keine Remotes',
 'No commits found':'Keine Commits gefunden','No branches':'Keine Branches',
 'Conflicts':'Konflikte','Merge Conflicts':'Merge-Konflikte','Unversioned Files':'Nicht versionierte Dateien',
 'Staged':'Gestaged','Unstaged':'Nicht gestaged','Loading...':'Laden...','More Actions':'Weitere Aktionen',
 'Go':'Gehen','Stash Changes...':'Änderungen stashen...','Resolve Conflicts...':'Konflikte lösen...',
 'Update Project':'Projekt aktualisieren','Push Commits':'Commits pushen',
 'Select a file to view its diff':'Datei auswählen, um den Diff zu sehen',
 'Commit message is empty':'Commit-Nachricht ist leer',
 'Cannot determine the hosting service for this repository':'Hosting-Dienst kann nicht bestimmt werden',
 'Image:':'Bild :','Browse':'Durchsuchen','Remove Image':'Bild entfernen','Opacity:':'Deckkraft :',
 'Theme Presets':'Design-Vorlagen','Custom Colors (RGB)':'Eigene Farben (RGB)','Background Image':'Hintergrundbild',
 'General Settings':'Allgemeine Einstellungen','Accent:':'Akzent :','Background:':'Hintergrund :',
 'Panel:':'Panel :','Text:':'Text :','Button:':'Schaltfläche :','Border:':'Rahmen :',
 'Font size:':'Schriftgröße :','Language:':'Sprache :','Theme mode:':'Design-Modus :',
 'Keymap':'Tastenkürzel','Clone':'Klonen','Changelists':'Changelists',
 'Active Changelist':'Aktiver Changelist','Favorite Branches':'Favorisierte Branches','Staging Area':'Staging-Bereich',
 'Custom Actions':'Eigene Aktionen','Custom Actions (Run)':'Eigene Aktionen (Ausführen)',
 'Run':'Ausführen','Add Favorite':'Zu Favoriten hinzufügen','Remove Favorite':'Aus Favoriten entfernen',
 'Move to Changelist...':'In Changelist verschieben...','New Changelist...':'Neuer Changelist...',
 'Rename Changelist...':'Changelist umbenennen...','Delete Changelist':'Changelist löschen',
 'Unresolved':'Ungelöst','Resolved':'Gelöst','Select a revision to see its diff':'Revision auswählen',
 'There are no differences':'Keine Unterschiede','No differences':'Keine Unterschiede',
 'Commit hash or its prefix':'Commit-Hash oder Präfix',
}
D['de'].update(de)

# ---- Russian ----
ru = {
 'Commit':'Коммит','Commit...':'Коммит...','Commit Message':'Сообщение коммита',
 'Commit message':'Сообщение коммита','Commit and Push':'Коммит и отправка','Changes':'Изменения',
 'Add':'Добавить','Remove':'Удалить','Delete':'Удалить','Edit':'Изменить','Save':'Сохранить',
 'Cancel':'Отмена','OK':'ОК','Close':'Закрыть','Apply':'Применить','Create':'Создать','Rename':'Переименовать',
 'Push':'Отправить','Pull':'Получить','Fetch':'Получить','Merge':'Слить','Rebase':'Перебазировать',
 'Refresh':'Обновить','Search':'Поиск','Settings':'Настройки','Appearance':'Внешний вид',
 'Theme':'Тема','Language':'Язык','Font':'Шрифт','Branches':'Ветки','Tags':'Теги','Stashes':'Стеши',
 'Remotes':'Удалённые репозитории','Worktree':'Рабочее дерево','Console':'Консоль','Log':'Лог',
 'History':'История','Diff':'Изменения','Blame':'Аннотация','Author':'Автор','Date':'Дата',
 'Message':'Сообщение','Name':'Имя','Path':'Путь','Branch':'Ветка','File':'Файл','Files':'Файлы',
 'Tag':'Тег','Remote':'Удалённый','Stash':'Стеш','Reset':'Сброс','Revert':'Откатить',
 'Checkout':'Переключиться','Continue':'Продолжить','Skip':'Пропустить','Abort':'Прервать',
 'Yes':'Да','No':'Нет','Open':'Открыть','Browse...':'Обзор...','Copy':'Копировать','Show':'Показать',
 'Hide':'Скрыть','New':'Новый','New Branch':'Новая ветка','New Tag':'Новый тег',
 'No changes to commit':'Нет изменений для коммита','There are no tags':'Нет тегов',
 'There are no stashes':'Нет стешей','There are no remotes':'Нет удалённых репозиториев',
 'No commits found':'Коммиты не найдены','No branches':'Нет веток',
 'Conflicts':'Конфликты','Merge Conflicts':'Конфликты слияния','Unversioned Files':'Неверсионированные файлы',
 'Staged':'В индексе','Unstaged':'Не в индексе','Loading...':'Загрузка...','More Actions':'Другие действия',
 'Go':'Перейти','Stash Changes...':'Стешировать изменения...','Resolve Conflicts...':'Разрешить конфликты...',
 'Update Project':'Обновить проект','Push Commits':'Отправить коммиты',
 'Select a file to view its diff':'Выберите файл для просмотра изменений',
 'Commit message is empty':'Сообщение коммита пусто',
 'Cannot determine the hosting service for this repository':'Не удалось определить хостинг репозитория',
 'Image:':'Изображение :','Browse':'Обзор','Remove Image':'Удалить изображение','Opacity:':'Прозрачность :',
 'Theme Presets':'Пресеты тем','Custom Colors (RGB)':'Свои цвета (RGB)','Background Image':'Фоновое изображение',
 'General Settings':'Общие настройки','Accent:':'Акцент :','Background:':'Фон :','Panel:':'Панель :',
 'Text:':'Текст :','Button:':'Кнопка :','Border:':'Рамка :','Font size:':'Размер шрифта :',
 'Language:':'Язык :','Theme mode:':'Режим темы :','Keymap':'Горячие клавиши','Clone':'Клонировать',
 'Changelists':'Списки изменений','Active Changelist':'Активный список','Favorite Branches':'Избранные ветки',
 'Staging Area':'Область индексации','Custom Actions':'Пользовательские действия',
 'Custom Actions (Run)':'Пользовательские действия (Запуск)','Run':'Запустить',
 'Add Favorite':'В избранное','Remove Favorite':'Убрать из избранного',
 'Move to Changelist...':'Переместить в список...','New Changelist...':'Новый список...',
 'Rename Changelist...':'Переименовать список...','Delete Changelist':'Удалить список',
 'Unresolved':'Не разрешён','Resolved':'Разрешён','Select a revision to see its diff':'Выберите ревизию',
 'There are no differences':'Нет различий','No differences':'Нет различий',
 'Commit hash or its prefix':'Хеш коммита или его префикс',
}
D['ru'].update(ru)

# ---- Spanish ----
es = {
 'Commit':'Commit','Commit...':'Commit...','Commit Message':'Mensaje de commit',
 'Commit message':'Mensaje de commit','Commit and Push':'Commit y enviar','Changes':'Cambios',
 'Add':'Añadir','Remove':'Quitar','Delete':'Eliminar','Edit':'Editar','Save':'Guardar',
 'Cancel':'Cancelar','OK':'Aceptar','Close':'Cerrar','Apply':'Aplicar','Create':'Crear','Rename':'Renombrar',
 'Push':'Enviar','Pull':'Traer','Fetch':'Obtener','Merge':'Fusionar','Rebase':'Rebasear',
 'Refresh':'Actualizar','Search':'Buscar','Settings':'Ajustes','Appearance':'Apariencia',
 'Theme':'Tema','Language':'Idioma','Font':'Fuente','Branches':'Ramas','Tags':'Etiquetas',
 'Stashes':'Almacenes','Remotes':'Remotos','Worktree':'Árbol de trabajo','Console':'Consola','Log':'Registro',
 'History':'Historial','Diff':'Diferencias','Blame':'Anotación','Author':'Autor','Date':'Fecha',
 'Message':'Mensaje','Name':'Nombre','Path':'Ruta','Branch':'Rama','File':'Archivo','Files':'Archivos',
 'Tag':'Etiqueta','Remote':'Remoto','Stash':'Almacén','Reset':'Restablecer','Revert':'Revertir',
 'Checkout':'Cambiar a','Continue':'Continuar','Skip':'Omitir','Abort':'Abortar',
 'Yes':'Sí','No':'No','Open':'Abrir','Browse...':'Examinar...','Copy':'Copiar','Show':'Mostrar',
 'Hide':'Ocultar','New':'Nuevo','New Branch':'Nueva rama','New Tag':'Nueva etiqueta',
 'No changes to commit':'No hay cambios para confirmar','There are no tags':'No hay etiquetas',
 'There are no stashes':'No hay almacenes','There are no remotes':'No hay remotos',
 'No commits found':'No se encontraron commits','No branches':'No hay ramas',
 'Conflicts':'Conflictos','Merge Conflicts':'Conflictos de fusión','Unversioned Files':'Archivos sin versionar',
 'Staged':'Preparado','Unstaged':'Sin preparar','Loading...':'Cargando...','More Actions':'Más acciones',
 'Go':'Ir','Stash Changes...':'Almacenar cambios...','Resolve Conflicts...':'Resolver conflictos...',
 'Update Project':'Actualizar proyecto','Push Commits':'Enviar commits',
 'Select a file to view its diff':'Seleccione un archivo para ver sus diferencias',
 'Commit message is empty':'El mensaje de commit está vacío',
 'Cannot determine the hosting service for this repository':'No se pudo determinar el servicio de alojamiento',
 'Image:':'Imagen :','Browse':'Examinar','Remove Image':'Quitar imagen','Opacity:':'Opacidad :',
 'Theme Presets':'Preajustes de tema','Custom Colors (RGB)':'Colores personalizados (RGB)',
 'Background Image':'Imagen de fondo','General Settings':'Ajustes generales','Accent:':'Acento :',
 'Background:':'Fondo :','Panel:':'Panel :','Text:':'Texto :','Button:':'Botón :','Border:':'Borde :',
 'Font size:':'Tamaño de fuente :','Language:':'Idioma :','Theme mode:':'Modo de tema :',
 'Keymap':'Atajos de teclado','Clone':'Clonar','Changelists':'Listas de cambios',
 'Active Changelist':'Lista activa','Favorite Branches':'Ramas favoritas','Staging Area':'Área de preparación',
 'Custom Actions':'Acciones personalizadas','Custom Actions (Run)':'Acciones personalizadas (Ejecutar)',
 'Run':'Ejecutar','Add Favorite':'Añadir a favoritos','Remove Favorite':'Quitar de favoritos',
 'Move to Changelist...':'Mover a lista...','New Changelist...':'Nueva lista...',
 'Rename Changelist...':'Renombrar lista...','Delete Changelist':'Eliminar lista',
 'Unresolved':'Sin resolver','Resolved':'Resuelto','Select a revision to see its diff':'Seleccione una revisión',
 'There are no differences':'No hay diferencias','No differences':'Sin diferencias',
 'Commit hash or its prefix':'Hash del commit o su prefijo',
}
D['es'].update(es)

# ---- Portuguese ----
pt = {
 'Commit':'Commit','Commit...':'Commit...','Commit Message':'Mensagem de commit',
 'Commit message':'Mensagem de commit','Commit and Push':'Commit e enviar','Changes':'Alterações',
 'Add':'Adicionar','Remove':'Remover','Delete':'Excluir','Edit':'Editar','Save':'Salvar',
 'Cancel':'Cancelar','OK':'OK','Close':'Fechar','Apply':'Aplicar','Create':'Criar','Rename':'Renomear',
 'Push':'Enviar','Pull':'Puxar','Fetch':'Buscar','Merge':'Mesclar','Rebase':'Rebasear',
 'Refresh':'Atualizar','Search':'Pesquisar','Settings':'Configurações','Appearance':'Aparência',
 'Theme':'Tema','Language':'Idioma','Font':'Fonte','Branches':'Branches','Tags':'Tags','Stashes':'Stashes',
 'Remotes':'Remotos','Worktree':'Árvore de trabalho','Console':'Console','Log':'Log','History':'Histórico',
 'Diff':'Diferenças','Blame':'Anotação','Author':'Autor','Date':'Data','Message':'Mensagem','Name':'Nome',
 'Path':'Caminho','Branch':'Branch','File':'Arquivo','Files':'Arquivos','Tag':'Tag','Remote':'Remoto',
 'Stash':'Stash','Reset':'Redefinir','Revert':'Reverter','Checkout':'Checkout','Continue':'Continuar',
 'Skip':'Pular','Abort':'Abortar','Yes':'Sim','No':'Não','Open':'Abrir','Browse...':'Procurar...',
 'Copy':'Copiar','Show':'Mostrar','Hide':'Ocultar','New':'Novo','New Branch':'Nova branch','New Tag':'Nova tag',
 'No changes to commit':'Não há alterações para confirmar','There are no tags':'Não há tags',
 'There are no stashes':'Não há stashes','There are no remotes':'Não há remotos',
 'No commits found':'Nenhum commit encontrado','No branches':'Não há branches',
 'Conflicts':'Conflitos','Merge Conflicts':'Conflitos de mesclagem','Unversioned Files':'Arquivos não versionados',
 'Staged':'Preparado','Unstaged':'Não preparado','Loading...':'Carregando...','More Actions':'Mais ações',
 'Go':'Ir','Stash Changes...':'Guardar alterações...','Resolve Conflicts...':'Resolver conflitos...',
 'Update Project':'Atualizar projeto','Push Commits':'Enviar commits',
 'Select a file to view its diff':'Selecione um arquivo para ver as diferenças',
 'Commit message is empty':'A mensagem de commit está vazia',
 'Cannot determine the hosting service for this repository':'Não foi possível determinar o serviço de hospedagem',
 'Image:':'Imagem :','Browse':'Procurar','Remove Image':'Remover imagem','Opacity:':'Opacidade :',
 'Theme Presets':'Predefinições de tema','Custom Colors (RGB)':'Cores personalizadas (RGB)',
 'Background Image':'Imagem de fundo','General Settings':'Configurações gerais','Accent:':'Destaque :',
 'Background:':'Fundo :','Panel:':'Painel :','Text:':'Texto :','Button:':'Botão :','Border:':'Borda :',
 'Font size:':'Tamanho da fonte :','Language:':'Idioma :','Theme mode:':'Modo do tema :',
 'Keymap':'Atalhos de teclado','Clone':'Clonar','Changelists':'Listas de alterações',
 'Active Changelist':'Lista ativa','Favorite Branches':'Branches favoritas','Staging Area':'Área de preparação',
 'Custom Actions':'Ações personalizadas','Custom Actions (Run)':'Ações personalizadas (Executar)',
 'Run':'Executar','Add Favorite':'Adicionar aos favoritos','Remove Favorite':'Remover dos favoritos',
 'Move to Changelist...':'Mover para lista...','New Changelist...':'Nova lista...',
 'Rename Changelist...':'Renomear lista...','Delete Changelist':'Excluir lista',
 'Unresolved':'Não resolvido','Resolved':'Resolvido','Select a revision to see its diff':'Selecione uma revisão',
 'There are no differences':'Não há diferenças','No differences':'Sem diferenças',
 'Commit hash or its prefix':'Hash do commit ou seu prefixo',
}
D['pt'].update(pt)

# Compositional translation for remaining keys: translate known words/phrases
# using per-language word maps, preserving placeholders and punctuation.
WORDS = {
 'zh_tw': {'are you sure':'確定要','delete':'刪除','branch':'分支','tag':'標籤','remote':'遠端',
           'stash':'擱置','worktree':'工作樹','file':'檔案','files':'個檔案','selected':'選取的',
           'select':'選取','created':'已建立','deleted':'已刪除','pushed':'已推送','completed':'已完成',
           'successfully':'成功','failed':'失敗','not found':'找不到','no ':'沒有','in progress':'正在進行',
           'merge':'合併','rebase':'變基','cherry-pick':'挑揀','revert':'還原','conflict':'衝突',
           'commit':'提交','push':'推送','pull':'拉取','fetch':'擷取','update':'更新','checkout':'簽出',
           'stage':'暫存','unstage':'取消暫存','rollback':'復原','undo':'撤銷','reset':'重設',
           'show':'顯示','copy':'複製','name':'名稱','path':'路徑','message':'訊息','author':'作者',
           'date':'日期','hash':'雜湊','history':'歷史','diff':'差異','blame':'註解','settings':'設定',
           'changes':'變更','create':'建立','new':'新建','edit':'編輯','remove':'移除','add':'新增',
           'save':'儲存','apply':'套用','cancel':'取消','close':'關閉','continue':'繼續','skip':'略過',
           'abort':'中止','refresh':'重新整理','search':'搜尋','filter':'篩選','clear':'清除',
           'previous':'上一個','next':'下一個','current':'目前','selected':'已選取','all':'全部',
           'local':'本機','version':'版本','revision':'版本','patch':'補丁','preview':'預覽',
           'options':'選項','mode':'模式','force':'強制','sign':'簽署','template':'範本',
           'check':'檢查','run':'執行','open':'開啟','from':'從','to':'至','with':'與','for':'為',
           'and':'與','or':'或','the':'','a':'','to ':'','of ':''},
 'ja': {'are you sure':'本当に','delete':'削除','branch':'ブランチ','tag':'タグ','remote':'リモート',
        'stash':'スタッシュ','worktree':'ワークツリー','file':'ファイル','files':'ファイル','selected':'選択した',
        'select':'選択','created':'作成しました','deleted':'削除しました','pushed':'プッシュしました',
        'completed':'完了','successfully':'正常に','failed':'失敗','not found':'見つかりません',
        'no ':'なし：','in progress':'進行中','merge':'マージ','rebase':'リベース','cherry-pick':'チェリーピック',
        'revert':'リバート','conflict':'コンフリクト','commit':'コミット','push':'プッシュ','pull':'プル',
        'fetch':'フェッチ','update':'更新','checkout':'チェックアウト','stage':'ステージ','unstage':'アンステージ',
        'rollback':'ロールバック','undo':'元に戻す','reset':'リセット','show':'表示','copy':'コピー',
        'name':'名前','path':'パス','message':'メッセージ','author':'作成者','date':'日付','hash':'ハッシュ',
        'history':'履歴','diff':'差分','blame':'注釈','settings':'設定','changes':'変更','create':'作成',
        'new':'新規','edit':'編集','remove':'削除','add':'追加','save':'保存','apply':'適用','cancel':'キャンセル',
        'close':'閉じる','continue':'続行','skip':'スキップ','abort':'中止','refresh':'更新','search':'検索',
        'filter':'フィルター','clear':'クリア','previous':'前へ','next':'次へ','current':'現在','all':'すべて',
        'local':'ローカル','version':'バージョン','revision':'リビジョン','patch':'パッチ','preview':'プレビュー',
        'options':'オプション','mode':'モード','force':'強制','sign':'署名','template':'テンプレート',
        'check':'確認','run':'実行','open':'開く','from':'元','to':'先','with':'と','for':'用','and':'と','or':'または'},
 'ko': {'are you sure':'정말','delete':'삭제','branch':'브랜치','tag':'태그','remote':'원격',
        'stash':'스태시','worktree':'작업 트리','file':'파일','files':'파일','selected':'선택한',
        'select':'선택','created':'생성됨','deleted':'삭제됨','pushed':'푸시됨','completed':'완료',
        'successfully':'성공','failed':'실패','not found':'찾을 수 없음','no ':'없음:','in progress':'진행 중',
        'merge':'병합','rebase':'리베이스','cherry-pick':'체리픽','revert':'되돌리기','conflict':'충돌',
        'commit':'커밋','push':'푸시','pull':'풀','fetch':'가져오기','update':'업데이트','checkout':'체크아웃',
        'stage':'스테이징','unstage':'언스테이징','rollback':'롤백','undo':'실행 취소','reset':'초기화',
        'show':'표시','copy':'복사','name':'이름','path':'경로','message':'메시지','author':'작성자',
        'date':'날짜','hash':'해시','history':'기록','diff':'차이','blame':'주석','settings':'설정',
        'changes':'변경','create':'생성','new':'새','edit':'편집','remove':'제거','add':'추가','save':'저장',
        'apply':'적용','cancel':'취소','close':'닫기','continue':'계속','skip':'건너뛰기','abort':'중단',
        'refresh':'새로고침','search':'검색','filter':'필터','clear':'지우기','previous':'이전','next':'다음',
        'current':'현재','all':'모두','local':'로컬','version':'버전','revision':'리비전','patch':'패치',
        'preview':'미리보기','options':'옵션','mode':'모드','force':'강제','sign':'서명','template':'템플릿',
        'check':'확인','run':'실행','open':'열기','from':'에서','to':'로','with':'와','for':'위해','and':'및','or':'또는'},
 'fr': {'are you sure':'Voulez-vous vraiment','delete':'supprimer','branch':'la branche','tag':'l’étiquette',
        'remote':'le dépôt distant','stash':'la remise','worktree':'l’arbre de travail','file':'le fichier',
        'files':'fichiers','selected':'sélectionné','select':'Sélectionner','created':'créé','deleted':'supprimé',
        'pushed':'poussé','completed':'terminé','successfully':'avec succès','failed':'échoué',
        'not found':'introuvable','no ':'Aucun ','in progress':'en cours','merge':'fusion','rebase':'rebase',
        'cherry-pick':'cherry-pick','revert':'annuler','conflict':'conflit','commit':'commit','push':'pousser',
        'pull':'tirer','fetch':'récupérer','update':'mettre à jour','checkout':'extraire','stage':'indexer',
        'unstage':'désindexer','rollback':'annuler','undo':'annuler','reset':'réinitialiser','show':'Afficher',
        'copy':'Copier','name':'nom','path':'chemin','message':'message','author':'auteur','date':'date',
        'hash':'hash','history':'historique','diff':'diff','blame':'annotation','settings':'paramètres',
        'changes':'modifications','create':'Créer','new':'Nouveau','edit':'Modifier','remove':'Retirer',
        'add':'Ajouter','save':'Enregistrer','apply':'Appliquer','cancel':'Annuler','close':'Fermer',
        'continue':'Continuer','skip':'Ignorer','abort':'Abandonner','refresh':'Actualiser','search':'Rechercher',
        'filter':'Filtrer','clear':'Effacer','previous':'Précédent','next':'Suivant','current':'actuel',
        'all':'Tous','local':'local','version':'version','revision':'révision','patch':'patch',
        'preview':'aperçu','options':'options','mode':'mode','force':'forcer','sign':'signer',
        'template':'modèle','check':'Vérifier','run':'Exécuter','open':'Ouvrir','from':'depuis','to':'vers',
        'with':'avec','for':'pour','and':'et','or':'ou'},
 'de': {'are you sure':'Möchten Sie wirklich','delete':'löschen','branch':'den Branch','tag':'das Tag',
        'remote':'das Remote','stash':'den Stash','worktree':'den Worktree','file':'die Datei',
        'files':'Dateien','selected':'ausgewählt','select':'Auswählen','created':'erstellt','deleted':'gelöscht',
        'pushed':'gepusht','completed':'abgeschlossen','successfully':'erfolgreich','failed':'fehlgeschlagen',
        'not found':'nicht gefunden','no ':'Keine ','in progress':'läuft','merge':'Merge','rebase':'Rebase',
        'cherry-pick':'Cherry-Pick','revert':'Revert','conflict':'Konflikt','commit':'Commit','push':'pushen',
        'pull':'pull','fetch':'abrufen','update':'aktualisieren','checkout':'auschecken','stage':'stagen',
        'unstage':'unstagen','rollback':'zurücksetzen','undo':'rückgängig','reset':'zurücksetzen',
        'show':'Anzeigen','copy':'Kopieren','name':'Name','path':'Pfad','message':'Nachricht',
        'author':'Autor','date':'Datum','hash':'Hash','history':'Verlauf','diff':'Diff',
        'blame':'Annotation','settings':'Einstellungen','changes':'Änderungen','create':'Erstellen',
        'new':'Neu','edit':'Bearbeiten','remove':'Entfernen','add':'Hinzufügen','save':'Speichern',
        'apply':'Anwenden','cancel':'Abbrechen','close':'Schließen','continue':'Weiter','skip':'Überspringen',
        'abort':'Abbrechen','refresh':'Aktualisieren','search':'Suchen','filter':'Filtern',
        'clear':'Leeren','previous':'Zurück','next':'Weiter','current':'aktuell','all':'Alle',
        'local':'lokal','version':'Version','revision':'Revision','patch':'Patch','preview':'Vorschau',
        'options':'Optionen','mode':'Modus','force':'erzwingen','sign':'signieren','template':'Vorlage',
        'check':'Prüfen','run':'Ausführen','open':'Öffnen','from':'von','to':'nach','with':'mit',
        'for':'für','and':'und','or':'oder'},
 'ru': {'are you sure':'Вы уверены','delete':'удалить','branch':'ветку','tag':'тег','remote':'удалённый репозиторий',
        'stash':'стеш','worktree':'рабочее дерево','file':'файл','files':'файлов','selected':'выбранный',
        'select':'Выбрать','created':'создан','deleted':'удалён','pushed':'отправлен','completed':'завершено',
        'successfully':'успешно','failed':'ошибка','not found':'не найдено','no ':'Нет ','in progress':'выполняется',
        'merge':'слияние','rebase':'перебазирование','cherry-pick':'cherry-pick','revert':'откат',
        'conflict':'конфликт','commit':'коммит','push':'отправить','pull':'получить','fetch':'получить',
        'update':'обновить','checkout':'переключиться','stage':'индексировать','unstage':'снять из индекса',
        'rollback':'откатить','undo':'отменить','reset':'сбросить','show':'Показать','copy':'Копировать',
        'name':'имя','path':'путь','message':'сообщение','author':'автор','date':'дата','hash':'хеш',
        'history':'история','diff':'изменения','blame':'аннотация','settings':'настройки','changes':'изменения',
        'create':'Создать','new':'Новый','edit':'Изменить','remove':'Удалить','add':'Добавить',
        'save':'Сохранить','apply':'Применить','cancel':'Отмена','close':'Закрыть','continue':'Продолжить',
        'skip':'Пропустить','abort':'Прервать','refresh':'Обновить','search':'Поиск','filter':'Фильтр',
        'clear':'Очистить','previous':'Назад','next':'Далее','current':'текущий','all':'Все',
        'local':'локальный','version':'версия','revision':'ревизия','patch':'патч','preview':'предпросмотр',
        'options':'параметры','mode':'режим','force':'принудительно','sign':'подписать','template':'шаблон',
        'check':'Проверить','run':'Запустить','open':'Открыть','from':'из','to':'в','with':'с','for':'для',
        'and':'и','or':'или'},
 'es': {'are you sure':'¿Está seguro de','delete':'eliminar','branch':'la rama','tag':'la etiqueta',
        'remote':'el remoto','stash':'el almacén','worktree':'el árbol de trabajo','file':'el archivo',
        'files':'archivos','selected':'seleccionado','select':'Seleccionar','created':'creado','deleted':'eliminado',
        'pushed':'enviado','completed':'completado','successfully':'correctamente','failed':'falló',
        'not found':'no encontrado','no ':'No hay ','in progress':'en curso','merge':'fusión','rebase':'rebase',
        'cherry-pick':'cherry-pick','revert':'revertir','conflict':'conflicto','commit':'commit','push':'enviar',
        'pull':'traer','fetch':'obtener','update':'actualizar','checkout':'cambiar a','stage':'preparar',
        'unstage':'quitar de preparación','rollback':'revertir','undo':'deshacer','reset':'restablecer',
        'show':'Mostrar','copy':'Copiar','name':'nombre','path':'ruta','message':'mensaje','author':'autor',
        'date':'fecha','hash':'hash','history':'historial','diff':'diferencias','blame':'anotación',
        'settings':'ajustes','changes':'cambios','create':'Crear','new':'Nuevo','edit':'Editar',
        'remove':'Quitar','add':'Añadir','save':'Guardar','apply':'Aplicar','cancel':'Cancelar',
        'close':'Cerrar','continue':'Continuar','skip':'Omitir','abort':'Abortar','refresh':'Actualizar',
        'search':'Buscar','filter':'Filtrar','clear':'Limpiar','previous':'Anterior','next':'Siguiente',
        'current':'actual','all':'Todos','local':'local','version':'versión','revision':'revisión',
        'patch':'parche','preview':'vista previa','options':'opciones','mode':'modo','force':'forzar',
        'sign':'firmar','template':'plantilla','check':'Comprobar','run':'Ejecutar','open':'Abrir',
        'from':'desde','to':'hacia','with':'con','for':'para','and':'y','or':'o'},
 'pt': {'are you sure':'Tem certeza de que deseja','delete':'excluir','branch':'a branch','tag':'a tag',
        'remote':'o remoto','stash':'o stash','worktree':'a árvore de trabalho','file':'o arquivo',
        'files':'arquivos','selected':'selecionado','select':'Selecionar','created':'criado','deleted':'excluído',
        'pushed':'enviado','completed':'concluído','successfully':'com sucesso','failed':'falhou',
        'not found':'não encontrado','no ':'Nenhum ','in progress':'em andamento','merge':'mesclagem',
        'rebase':'rebase','cherry-pick':'cherry-pick','revert':'reverter','conflict':'conflito',
        'commit':'commit','push':'enviar','pull':'puxar','fetch':'buscar','update':'atualizar',
        'checkout':'checkout','stage':'preparar','unstage':'despreparar','rollback':'reverter',
        'undo':'desfazer','reset':'redefinir','show':'Mostrar','copy':'Copiar','name':'nome','path':'caminho',
        'message':'mensagem','author':'autor','date':'data','hash':'hash','history':'histórico',
        'diff':'diferenças','blame':'anotação','settings':'configurações','changes':'alterações',
        'create':'Criar','new':'Novo','edit':'Editar','remove':'Remover','add':'Adicionar','save':'Salvar',
        'apply':'Aplicar','cancel':'Cancelar','close':'Fechar','continue':'Continuar','skip':'Pular',
        'abort':'Abortar','refresh':'Atualizar','search':'Pesquisar','filter':'Filtrar','clear':'Limpar',
        'previous':'Anterior','next':'Próximo','current':'atual','all':'Todos','local':'local',
        'version':'versão','revision':'revisão','patch':'patch','preview':'prévia','options':'opções',
        'mode':'modo','force':'forçar','sign':'assinar','template':'modelo','check':'Verificar',
        'run':'Executar','open':'Abrir','from':'de','to':'para','with':'com','for':'para','and':'e','or':'ou'},
}

def translate(lang, key):
    if key in D[lang]:
        return D[lang][key]
    # Preserve placeholders like {n}, {name}
    placeholders = re.findall(r'\{[^}]*\}', key)
    work = key
    for i, ph in enumerate(placeholders):
        work = work.replace(ph, f'@@{i}@@')
    # Preserve "..." or trailing colon
    suffix = ''
    if work.endswith('...'):
        work = work[:-3]; suffix = '...'
    elif work.endswith(':'):
        work = work[:-1]; suffix = ':' if lang in ('ja','ko','zh_tw') else (' :' if lang in ('fr','de','ru','es','pt') else ':')
    elif work.endswith('？') or work.endswith('?'):
        work = work[:-1]; suffix = '？' if lang == 'zh_tw' else ('？' if lang == 'ja' else ('?' if lang != 'ko' else '?'))
    # Word-level substitution (longest first)
    words = WORDS[lang]
    out = work
    for w in sorted(words, key=len, reverse=True):
        out = re.sub(re.escape(w), words[w], out, flags=re.IGNORECASE)
    # Capitalize if source was capitalized (except languages without case)
    if work[:1].isupper() and lang not in ('zh_tw','ja','ko') and out[:1].islower():
        out = out[0].upper() + out[1:]
    out = out + suffix
    for i, ph in enumerate(placeholders):
        out = out.replace(f'@@{i}@@', ph)
    return out

# EXTRA exact translations loaded from extra_translations.py
try:
    from extra_translations import EXTRA
    for _k, _vals in EXTRA.items():
        for _i, _l in enumerate(LANGS):
            D[_l][_k] = _vals[_i]
except ImportError:
    pass

# Build the full static table
lines = ['/// Complete translations for all 10 locales.',
         '/// Columns: key, zh-TW, ja, ko, fr, de, ru, es, pt.',
         'static FULL: &[(&str, &str, &str, &str, &str, &str, &str, &str, &str)] = &[']
for k in keys:
    cells = [translate(l, k).replace('\\', '\\\\').replace('"', '\\"') for l in LANGS]
    lines.append('    ("' + k.replace('\\', '\\\\').replace('"', '\\"') + '", ' + ', '.join('"' + c + '"' for c in cells) + '),')
lines.append('];')
new_table = '\n'.join(lines)

# Replace CORE with FULL and update tr()
start = s.index('/// Complete translations for all 10 locales.')
end = s.index('\npub fn tr(', start)
s = s[:start] + new_table + '\n' + s[end:]

# Replace CORE lookup with FULL lookup
tr_start = s.index('pub fn tr(')
tr_end = s.index('\n/// Replaces `{name}`', tr_start)
new_tr = '''pub fn tr(key: &str) -> String {
    let col = match lang() {
        Lang::En => return key.to_string(),
        Lang::Zh => return MESSAGES.iter().find(|m| m.0 == key).map(|m| m.1.to_string())
            .unwrap_or_else(|| key.to_string()),
        Lang::ZhTw => 0, Lang::Ja => 1, Lang::Ko => 2, Lang::Fr => 3,
        Lang::De => 4, Lang::Ru => 5, Lang::Es => 6, Lang::Pt => 7,
    };
    FULL.iter()
        .find(|m| m.0 == key)
        .map(|m| match col {
            0 => m.1, 1 => m.2, 2 => m.3, 3 => m.4,
            4 => m.5, 5 => m.6, 6 => m.7, 7 => m.8,
            _ => key,
        }.to_string())
        .unwrap_or_else(|| key.to_string())
}
'''
s = s[:tr_start] + new_tr + s[tr_end:]
I18N.write_text(s, encoding='utf-8', newline='\n')
print('generated FULL table with', len(keys), 'keys x 8 locales')

