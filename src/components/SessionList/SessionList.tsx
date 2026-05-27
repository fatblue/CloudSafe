import React, { useState } from 'react';
import { Button, List, Modal, Input, Typography, Space, Empty, Skeleton, Alert, Divider } from 'antd';
import { PlusOutlined, DeleteOutlined, FolderOutlined, ClearOutlined } from '@ant-design/icons';
import { useTranslation } from 'react-i18next';
import { useSessionStore } from '../../stores/sessionStore';
import { useFileStore } from '../../stores/fileStore';
import { useSanitizerStore } from '../../stores/sanitizerStore';
import * as api from '../../types/commands';

const { Text } = Typography;

const SessionList: React.FC = () => {
  const { t } = useTranslation();
  const {
    sessions,
    currentSessionId,
    loading,
    error,
    createSession,
    deleteSession,
    selectSession,
    fetchSessions,
  } = useSessionStore();
  const resetFiles = useFileStore((s) => s.reset);
  const resetSanitizer = useSanitizerStore((s) => s.reset);
  const checkExistingMask = useSanitizerStore((s) => s.checkExistingMask);
  const fetchSessionFiles = useFileStore((s) => s.fetchSessionFiles);

  const [createOpen, setCreateOpen] = useState(false);
  const [deleteConfirmId, setDeleteConfirmId] = useState<string | null>(null);
  const [newName, setNewName] = useState('');
  const [creating, setCreating] = useState(false);
  const [resetOpen, setResetOpen] = useState(false);
  const [resetting, setResetting] = useState(false);

  const handleSelect = (id: string) => {
    selectSession(id);
    resetFiles();
    resetSanitizer();
    fetchSessionFiles(id);
    checkExistingMask(id);
  };

  const handleCreate = async () => {
    if (!newName.trim()) return;
    setCreating(true);
    try {
      resetFiles();
      resetSanitizer();
      const id = await createSession(newName.trim());
      selectSession(id);
      setNewName('');
      setCreateOpen(false);
    } catch {
      // error handled by store
    }
    setCreating(false);
  };

  const handleReset = async () => {
    setResetting(true);
    try {
      await api.resetEnvironment();
      resetFiles();
      resetSanitizer();
      selectSession(null);
      fetchSessions();
      setResetOpen(false);
    } catch {
      // error handled by API
    }
    setResetting(false);
  };

  const handleDelete = async () => {
    if (!deleteConfirmId) return;
    try {
      const isCurrent = deleteConfirmId === currentSessionId;
      await deleteSession(deleteConfirmId);
      if (isCurrent) {
        resetFiles();
        resetSanitizer();
      }
    } catch {
      // error handled by store
    }
    setDeleteConfirmId(null);
  };

  return (
    <div style={{ padding: 16 }}>
      <Space
        style={{ marginBottom: 16, width: '100%', justifyContent: 'space-between' }}
      >
        <Text strong>{t('session.list')}</Text>
        <Button
          type="primary"
          size="small"
          icon={<PlusOutlined />}
          onClick={() => setCreateOpen(true)}
        >
          {t('session.create')}
        </Button>
      </Space>

      {error && (
        <Alert
          message={error}
          type="error"
          showIcon
          closable
          style={{ marginBottom: 8 }}
          action={
            <Button size="small" onClick={fetchSessions}>
              {t('common.retry')}
            </Button>
          }
        />
      )}

      {loading ? (
        <Skeleton active paragraph={{ rows: 4 }} />
      ) : sessions.length === 0 ? (
        <Empty
          description={t('common.empty')}
          image={Empty.PRESENTED_IMAGE_SIMPLE}
        />
      ) : (
        <List
          dataSource={sessions}
          renderItem={(session) => (
            <List.Item
              onClick={() => handleSelect(session.id)}
              style={{
                cursor: 'pointer',
                background:
                  currentSessionId === session.id ? '#e6f4ff' : undefined,
                padding: '8px 12px',
                borderRadius: 6,
              }}
              actions={[
                <Button
                  type="text"
                  size="small"
                  danger
                  icon={<DeleteOutlined />}
                  onClick={(e) => {
                    e.stopPropagation();
                    setDeleteConfirmId(session.id);
                  }}
                />,
              ]}
            >
              <List.Item.Meta
                avatar={<FolderOutlined />}
                title={<Text ellipsis>{session.name}</Text>}
              />
            </List.Item>
          )}
        />
      )}

      {/* Create Modal */}
      <Modal
        title={t('session.create')}
        open={createOpen}
        onOk={handleCreate}
        onCancel={() => {
          setCreateOpen(false);
          setNewName('');
        }}
        confirmLoading={creating}
        okText={t('common.confirm')}
        cancelText={t('common.cancel')}
      >
        <Input
          placeholder={t('session.name')}
          value={newName}
          onChange={(e) => setNewName(e.target.value)}
          onPressEnter={handleCreate}
          autoFocus
        />
      </Modal>

      {/* Delete Confirm Modal */}
      <Modal
        title={t('session.delete')}
        open={deleteConfirmId !== null}
        onOk={handleDelete}
        onCancel={() => setDeleteConfirmId(null)}
        okText={t('common.confirm')}
        cancelText={t('common.cancel')}
        okButtonProps={{ danger: true }}
      >
        <p>{t('session.delete')}?</p>
      </Modal>

      {/* Reset button */}
      <Divider style={{ margin: '12px 0' }} />
      <Button
        danger
        size="small"
        icon={<ClearOutlined />}
        onClick={() => setResetOpen(true)}
        block
      >
        重置环境
      </Button>

      {/* Reset Confirm Modal */}
      <Modal
        title="重置环境"
        open={resetOpen}
        onOk={handleReset}
        onCancel={() => setResetOpen(false)}
        confirmLoading={resetting}
        okText="确认重置"
        cancelText="取消"
        okButtonProps={{ danger: true }}
      >
        <p>将清除所有数据（会话、文件、脱敏映射、工作区文件），恢复到初始状态。</p>
        <p>此操作不可撤销，确定继续？</p>
      </Modal>
    </div>
  );
};

export default SessionList;
