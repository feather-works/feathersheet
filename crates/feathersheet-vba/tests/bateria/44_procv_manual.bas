' Busca manual em outra aba com laço e Exit For (o PROCV "na mão" que muita macro faz).
'@abas Pedidos, Precos
'@dados Precos!A1 = P1 | 9.9
'@dados Precos!A2 = P2 | 15
'@dados Precos!A3 = P3 | 4
'@dados Pedidos!A1 = P3 | 2
'@dados Pedidos!A2 = P9 | 1
'@dados Pedidos!A3 = P2 | 3
'@espera Pedidos!C1 = 8
'@espera Pedidos!C2 = não encontrado
'@espera Pedidos!C3 = 45
Sub Teste()
    Dim i As Long, j As Long, achou As Boolean
    Dim wsP As Worksheet, wsT As Worksheet
    Set wsP = ThisWorkbook.Sheets("Pedidos")
    Set wsT = ThisWorkbook.Sheets("Precos")
    For i = 1 To wsP.Cells(wsP.Rows.Count, 1).End(xlUp).Row
        achou = False
        For j = 1 To wsT.Cells(wsT.Rows.Count, 1).End(xlUp).Row
            If wsT.Cells(j, 1).Value = wsP.Cells(i, 1).Value Then
                wsP.Cells(i, 3).Value = wsT.Cells(j, 2).Value * wsP.Cells(i, 2).Value
                achou = True
                Exit For
            End If
        Next j
        If Not achou Then wsP.Cells(i, 3).Value = "não encontrado"
    Next i
End Sub
