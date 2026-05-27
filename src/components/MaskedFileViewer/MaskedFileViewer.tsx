import React, { useState, useRef, useEffect, useCallback } from 'react';
import { Card, Button, Space, Tag, Typography, Alert, Spin, message, Input } from 'antd';
import { PlusOutlined, FileTextOutlined } from '@ant-design/icons';
import * as api from '../../types/commands';

const { Text } = Typography;

const categoryOptions = [
  'CUSTOM', 'PERSON', 'PHONE_NUMBER', 'EMAIL', 'ID_NUMBER',
  'BANK_CARD', 'ADDRESS', 'ORGANIZATION', 'LOCATION', 'IP_ADDRESS',
];

interface Props {
  file: api.MaskedFileInfo;
  sessionId: string;
  onMappingUpdated: () => void;
}

// Regex to match placeholders like [PHONE_1], [CUSTOM_2]
const PLACEHOLDER_RE = /\[([A-Z][A-Z_]+)_(\d+)\]/g;

const MaskedFileViewer: React.FC<Props> = ({ file, sessionId, onMappingUpdated }) => {
  const [content, setContent] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [selection, setSelection] = useState<{ text: string; rect: DOMRect } | null>(null);
  const [showCategoryInput, setShowCategoryInput] = useState(false);
  const [selectedCategory, setSelectedCategory] = useState('CUSTOM');
  const [processing, setProcessing] = useState(false);
  const contentRef = useRef<HTMLDivElement>(null);

  const loadFile = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const text = await api.readMaskedFile(file.masked_path);
      setContent(text);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  }, [file.masked_path]);

  useEffect(() => {
    loadFile();
  }, [loadFile]);

  // Handle text selection
  const handleMouseUp = () => {
    const sel = window.getSelection();
    if (!sel || sel.isCollapsed || !sel.toString().trim()) {
      setSelection(null);
      return;
    }
    // Ignore if selection is inside a placeholder tag
    const node = sel.anchorNode?.parentElement;
    if (node?.closest('[data-placeholder]')) {
      setSelection(null);
      return;
    }
    const range = sel.getRangeAt(0);
    const rect = range.getBoundingClientRect();
    setSelection({ text: sel.toString().trim(), rect });
  };

  const handleMarkSensitive = async () => {
    if (!selection?.text) return;
    setProcessing(true);
    try {
      await api.addSensitiveWord(sessionId, selection.text, selectedCategory);
      message.success(`已标记"${selection.text}" → ${selectedCategory}`);
      setSelection(null);
      setShowCategoryInput(false);
      setSelectedCategory('CUSTOM');
      await loadFile(); // reload with updated masking
      onMappingUpdated();
    } catch (err) {
      message.error(String(err));
    } finally {
      setProcessing(false);
    }
  };

  const handleUnmark = async (placeholder: string) => {
    setProcessing(true);
    try {
      await api.removePlaceholder(sessionId, placeholder);
      message.success(`已取消脱敏: ${placeholder}`);
      await loadFile();
      onMappingUpdated();
    } catch (err) {
      message.error(String(err));
    } finally {
      setProcessing(false);
    }
  };

  // Render content with placeholder highlights
  const renderContent = () => {
    if (!content) return null;
    const parts: React.ReactNode[] = [];
    let lastIndex = 0;
    let match: RegExpExecArray | null;

    // Reset regex state
    PLACEHOLDER_RE.lastIndex = 0;
    const text = content;

    while ((match = PLACEHOLDER_RE.exec(text)) !== null) {
      // Text before placeholder
      if (match.index > lastIndex) {
        parts.push(
          <span key={`t${lastIndex}`}>{text.slice(lastIndex, match.index)}</span>,
        );
      }

      const fullMatch = match[0];
      // Render placeholder as clickable tag
      parts.push(
        <Tag
          key={`p${match.index}`}
          color="blue"
          style={{ cursor: 'pointer', margin: '2px 0' }}
          data-placeholder={fullMatch}
          closable
          onClose={() => handleUnmark(fullMatch)}
        >
          {fullMatch}
        </Tag>,
      );

      lastIndex = match.index + fullMatch.length;
    }

    // Remaining text
    if (lastIndex < text.length) {
      parts.push(<span key={`t${lastIndex}`}>{text.slice(lastIndex)}</span>);
    }

    return parts;
  };

  if (loading) {
    return (
      <Card size="small" title={file.masked_name} style={{ marginTop: 8 }}>
        <div style={{ textAlign: 'center', padding: 40 }}><Spin /></div>
      </Card>
    );
  }

  if (error) {
    return (
      <Card size="small" title={file.masked_name} style={{ marginTop: 8 }}>
        <Alert message={error} type="error" showIcon />
      </Card>
    );
  }

  return (
    <Card
      size="small"
      title={
        <Space>
          <FileTextOutlined />
          <span>{file.masked_name}</span>
        </Space>
      }
      style={{ marginTop: 8, position: 'relative' }}
    >
      {/* Floating action for text selection */}
      {selection && !showCategoryInput && (
        <div
          style={{
            position: 'fixed',
            top: selection.rect.top - 48,
            left: selection.rect.left,
            zIndex: 1000,
          }}
        >
          <Button
            type="primary"
            size="small"
            icon={<PlusOutlined />}
            onClick={() => setShowCategoryInput(true)}
          >
            标记敏感词
          </Button>
        </div>
      )}

      {/* Category selector */}
      {selection && showCategoryInput && (
        <Card
          size="small"
          style={{
            position: 'fixed',
            top: selection.rect.top - 120,
            left: selection.rect.left,
            zIndex: 1000,
            boxShadow: '0 4px 12px rgba(0,0,0,0.15)',
          }}
        >
          <Space direction="vertical" size={4}>
            <Text strong>标记: "{selection.text}"</Text>
            <Input
              size="small"
              value={selectedCategory}
              onChange={(e) => setSelectedCategory(e.target.value.toUpperCase())}
              placeholder="输入类别"
              style={{ width: 180 }}
            />
            <Space>
              {categoryOptions.map((cat) => (
                <Tag
                  key={cat}
                  color={selectedCategory === cat ? 'blue' : 'default'}
                  style={{ cursor: 'pointer' }}
                  onClick={() => setSelectedCategory(cat)}
                >
                  {cat}
                </Tag>
              ))}
            </Space>
            <Space>
              <Button type="primary" size="small" loading={processing} onClick={handleMarkSensitive}>
                确认标记
              </Button>
              <Button
                size="small"
                onClick={() => {
                  setShowCategoryInput(false);
                  setSelection(null);
                }}
              >
                取消
              </Button>
            </Space>
          </Space>
        </Card>
      )}

      {/* File content */}
      <div
        ref={contentRef}
        onMouseUp={handleMouseUp}
        style={{
          whiteSpace: 'pre-wrap',
          wordBreak: 'break-word',
          maxHeight: 500,
          overflow: 'auto',
          padding: 12,
          background: '#fafafa',
          borderRadius: 6,
          fontSize: 14,
          lineHeight: 1.6,
          userSelect: 'text',
        }}
      >
        {renderContent()}
      </div>

      <div style={{ marginTop: 8 }}>
        <Text type="secondary" style={{ fontSize: 12 }}>
          提示: 选中文本可标记为敏感词；点击占位符上的 × 可取消脱敏
        </Text>
      </div>
    </Card>
  );
};

export default MaskedFileViewer;
