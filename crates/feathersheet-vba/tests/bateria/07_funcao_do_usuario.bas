' Função do usuário (UDF) usada pela Sub, com faixas de comissão.
'@dados A1 = 1000
'@dados A2 = 6000
'@dados A3 = 12000
'@espera B1 = 30
'@espera B2 = 300
'@espera B3 = 960
Function Comissao(ByVal valor As Double) As Double
    If valor > 10000 Then
        Comissao = valor * 0.08
    ElseIf valor > 5000 Then
        Comissao = valor * 0.05
    Else
        Comissao = valor * 0.03
    End If
End Function

Sub Teste()
    Dim i As Integer
    For i = 1 To 3
        Cells(i, 2).Value = Comissao(Cells(i, 1).Value)
    Next i
End Sub
