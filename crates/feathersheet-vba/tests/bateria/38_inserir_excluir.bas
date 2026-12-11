' Insere linha e coluna, exclui coluna: as células andam como no Excel.
'@dados A1 = a | b | c
'@dados A2 = d | e | f
'@espera A1 = 
'@espera A2 = a
'@espera B2 = c
'@espera A3 = d
'@espera B3 = f
'@espera C2 = 
Sub Teste()
    Rows(1).Insert Shift:=xlDown
    Columns("B").Delete
End Sub
