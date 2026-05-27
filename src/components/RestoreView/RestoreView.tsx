import React, { useState } from 'react';
import { Card, Button, Space, Typography, Input, message, Alert, Tag } from 'antd';
import { UploadOutlined, SwapOutlined, SaveOutlined, FileTextOutlined } from '@ant-design/icons';
import { open } from '@tauri-apps/plugin-dialog';
import * as api from '../../types/commands';

const { Text } = Typography;
const { TextArea } = Input;

interface Props {
  sessionId: string;
}

const RestoreView: React.FC<Props> = ({ sessionId }) => {
  const [inputText, setInputText] = useState('');
  const [restoredText, setRestoredText] = useState<string | null>(null);
  const [editableText, setEditableText] = useState('');
  const [mappingCount, setMappingCount] = useState(0);
  const [restoring, setRestoring] = useState(false);
  const [saving, setSaving] = useState(false);
  const [savedPath, setSavedPath] = useState<string | null>(null);

  const handleImportFile = async () => {
    try {
      const selected = await open({
        multiple: false,
        filters: [{ name: 'Text', extensions: ['txt', 'md', 'html', 'json'] }],
      });
      if (!selected) return;
      const text = await api.readMaskedFile(selected as string);
      setInputText(text);
      setRestoredText(null);
      setSavedPath(null);
    } catch (err) {
      message.error(`导入文件失败: ${err}`);
    }
  };

  const handleRestore = async () => {
    if (!inputText.trim()) {
      message.warning('请先导入或粘贴报告文本');
      return;
    }
    setRestoring(true);
    try {
      const result = await api.restoreReport(sessionId, inputText);
      setRestoredText(result.text);
      setEditableText(result.text);
      setMappingCount(result.mapping_count);
      setSavedPath(null);
      message.success(`已恢复 ${result.mapping_count} 个脱敏词`);
    } catch (err) {
      message.error(String(err));
    } finally {
      setRestoring(false);
    }
  };

  const handleSave = async () => {
    if (!editableText.trim()) return;
    setSaving(true);
    try {
      const path = await api.saveRestored(sessionId, editableText);
      setSavedPath(path);
      message.success('保存成功');
    } catch (err) {
      message.error(String(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <Card
      title={
        <Space>
          <FileTextOutlined />
          <Text strong>还原报告</Text>
        </Space>
      }
      style={{ marginTop: 16 }}
    >
      <Space direction="vertical" style={{ width: '100%' }} size={16}>
        {/* Step 1: Import report */}
        <Card size="small" title="1. 导入处理后的报告" type="inner">
          <Space direction="vertical" style={{ width: '100%' }} size={8}>
            <Button icon={<UploadOutlined />} onClick={handleImportFile}>
              从文件导入
            </Button>
            <Text type="secondary" style={{ fontSize: 12 }}>
              或直接粘贴报告文本
            </Text>
            <TextArea
              rows={6}
              value={inputText}
              onChange={(e) => {
                setInputText(e.target.value);
                setRestoredText(null);
                setSavedPath(null);
              }}
              placeholder="请导入或粘贴 AI 处理后的报告文本..."
            />
          </Space>
        </Card>

        {/* Step 2: Restore */}
        {inputText.trim() && (
          <Card size="small" title="2. 恢复脱敏词" type="inner">
            <Button
              type="primary"
              icon={<SwapOutlined />}
              onClick={handleRestore}
              loading={restoring}
            >
              恢复脱敏词
            </Button>
            {mappingCount > 0 && (
              <Text style={{ marginLeft: 12 }} type="secondary">
                共 <Tag>{mappingCount}</Tag> 个脱敏映射
              </Text>
            )}
          </Card>
        )}

        {/* Step 3: Edit and save */}
        {restoredText !== null && (
          <Card size="small" title="3. 审阅并保存" type="inner">
            <Space direction="vertical" style={{ width: '100%' }} size={8}>
              <TextArea
                rows={12}
                value={editableText}
                onChange={(e) => {
                  setEditableText(e.target.value);
                  setSavedPath(null);
                }}
                style={{ fontFamily: 'monospace' }}
              />
              <Space>
                <Button
                  type="primary"
                  icon={<SaveOutlined />}
                  onClick={handleSave}
                  loading={saving}
                >
                  保存
                </Button>
                {savedPath && (
                  <Alert
                    type="success"
                    message={`已保存至: ${savedPath}`}
                    style={{ margin: 0, padding: '4px 12px', fontSize: 12 }}
                    showIcon
                  />
                )}
              </Space>
            </Space>
          </Card>
        )}
      </Space>
    </Card>
  );
};

export default RestoreView;
