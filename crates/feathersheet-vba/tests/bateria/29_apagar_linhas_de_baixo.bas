' Apaga as linhas repetidas de baixo para cima (o jeito certo de excluir num laço).
'@dados A1 = x
'@dados A2 = x
'@dados A3 = y
'@dados A4 = y
'@dados A5 = y
'@dados A6 = z
'@espera A1 = x
'@espera A2 = y
'@espera A3 = z
'@espera A4 = 
Sub Teste()
    Dim i As Long
    For i = Cells(Rows.Count, "A").End(xlUp).Row To 2 Step -1
        If Cells(i, "A").Value = Cells(i - 1, "A").Value Then
            Rows(i).Delete
        End If
    Next i
End Sub
