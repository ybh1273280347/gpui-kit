[(line_comment) (block_comment) (comment_environment)] @comment
(_ command: _ @keyword)
(generic_command command: (command_name) @function)
[(begin name: (curly_group_text) @type)
 (end name: (curly_group_text) @type)]
[(section text: (curly_group) @title)
 (subsection text: (curly_group) @title)
 (subsubsection text: (curly_group) @title)
 (chapter text: (curly_group) @title)]
(label_definition name: (_) @label)
(label_reference names: (_) @link_text)
(citation keys: (_) @constant)
(path) @string
(uri) @link_uri
(placeholder) @variable
(source_code) @text.literal
(math_delimiter) @punctuation.special
(operator) @operator
["{" "}" "[" "]"] @punctuation.bracket
